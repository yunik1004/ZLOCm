//! The zlocm command line.
//!
//! `zlocm ptx FILE KERNEL [SM]`: the PTX zlocm makes of a kernel in FILE (a code object, an offload bundle or a
//! host binary with `.hip_fatbin`), for `sm_SM` (86 by default).
//!
//! `zlocm coverage FILE...`: translates every kernel in the files and counts, on standard output only, what
//! stopped the ones that failed.
//!
//! `ptx`, `coverage` and `check` take the architecture's kernels `ZLOCM_ARCH` names (gfx950 by default).
//!
//! `zlocm check FILE...`: like `coverage`, and also assembles each translation with `ptxas` (from PATH, for
//! sm_86), counting what ptxas rejects; as many ptxas at once as the memory each is expected to take (from the
//! PTX size) lets in three quarters of the available memory (ZLOCM_PTXAS_MIB to choose the MiB).
//!
//! `zlocm precompile FILE...`: fills the kernel cache (`ZLOCM_CACHE`, as zlocm-hip reads it) with the objects of
//! the functions kernels in the files share (`Module::parts`: torch's dtype-casting ones), each compiled once by
//! `ptxas -c` for sm_86 (ZLOCM_SM to choose) under the same memory budget as `check`, so that no process compiles
//! them when it first runs such a kernel. The objects are keyed by ptxas's version, which is nvPTXCompiler's when
//! both come from one CUDA toolkit (zlocm-so's `libnvptxcompiler.so`). `ZLOCM_MAX_KIB` leaves out larger functions;
//! `ZLOCM_LIST_ONLY=DIR` only lists those left to compile, writing each's PTX to DIR.
//!
//! `zlocm extract OUT LIST`: every code object of a known architecture in the files listed in LIST, written once
//! per content to `OUT/<arch>/<hash>.co`, with `OUT/index.tsv` (hash, arch, source) and `OUT/machs.tsv`.
//! Code objects are written uncompressed and add up quickly (an image's gfx950 objects alone are tens of GB):
//! check free space before extracting from a whole image.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("zlocm: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Res {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["extract", out, list] => extract(Path::new(out), Path::new(list)),
        ["ptx", file, kernel] => ptx(Path::new(file), kernel, 86),
        ["ptx", file, kernel, sm] => ptx(Path::new(file), kernel, sm.parse()?),
        ["coverage", files @ ..] if !files.is_empty() => coverage(files, false),
        ["check", files @ ..] if !files.is_empty() => coverage(files, true),
        ["precompile", files @ ..] if !files.is_empty() => precompile(files),
        _ => Err("usage: zlocm ptx FILE KERNEL [SM] | zlocm coverage FILE... | zlocm check FILE... | \
                  zlocm precompile FILE... | zlocm extract OUT LIST"
            .into()),
    }
}

/// The architecture `ZLOCM_ARCH` names, gfx950 by default.
fn arch() -> Result<&'static zlocm_isa::Profile, Box<dyn std::error::Error>> {
    let name = std::env::var("ZLOCM_ARCH").unwrap_or_else(|_| "gfx950".into());
    zlocm_isa::profile(&name).ok_or_else(|| format!("unknown architecture {name}").into())
}

/// The code objects of the architecture in `path`.
fn objects(path: &Path) -> Result<Vec<zlocm_loader::CodeObject>, Box<dyn std::error::Error>> {
    let mach = arch()?.elf_mach;
    Ok(zlocm_loader::extract_for(&fs::read(path)?, mach)?)
}

fn ptx(path: &Path, name: &str, sm: u32) -> Res {
    let profile = arch()?;
    for co in objects(path)? {
        if let Ok(k) = zlocm_loader::kernel::kernel(&co.data, name) {
            let image = zlocm_loader::kernel::image(&co.data)?;
            let m = zlocm_ptx::translate(&k, &image, profile, sm)?;
            if m.ptx.is_empty() {
                // Too large to be made whole: its parts, each a module of its own.
                for (n, part) in m.parts.iter().enumerate() {
                    print!("// part {n}\n{part}");
                }
            } else {
                print!("{}", m.ptx);
            }
            return Ok(());
        }
    }
    Err(format!("no {} kernel {name} in {}", profile.name, path.display()).into())
}

/// The memory, in MiB, the ptxas running at once may together take: three quarters of the available memory
/// (ZLOCM_PTXAS_MIB to choose).
fn ptxas_budget() -> u64 {
    if let Some(n) = std::env::var("ZLOCM_PTXAS_MIB").ok().and_then(|n| n.parse().ok()) {
        return n;
    }
    let meminfo = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let kib: u64 = meminfo
        .lines()
        .find_map(|l| l.strip_prefix("MemAvailable:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
        .unwrap_or(0);
    kib / 1024 * 3 / 4
}

/// The memory, in MiB, ptxas is expected to take for PTX of `bytes`, with a quarter to spare: it grows faster
/// than the size, as about 1.4 GiB at 4.9 MB times the size ratio to the power 1.4 (measured: 2.9 GiB for an 8 MB
/// gfx1250 attention kernel, 9.6 GiB for an 18.7 MB torch elementwise kernel with dtype casts); 256 MiB at least.
fn ptxas_mib(bytes: usize) -> u64 {
    let mib = 1434.0 * (bytes as f64 / 4.9e6).powf(1.4) * 1.25;
    (mib as u64).max(256)
}

/// A share of the ptxas memory budget (the MiB left, and a signal when some come back), held until dropped.
struct Slot<'a> {
    budget: &'a (Mutex<u64>, std::sync::Condvar),
    mib: u64,
}

impl<'a> Slot<'a> {
    /// Waits until `mib` are left, or until nothing else holds any (a ptxas larger than the whole budget runs
    /// alone), and takes them.
    fn take(budget: &'a (Mutex<u64>, std::sync::Condvar), total: u64, mib: u64) -> Self {
        let mut left = budget.0.lock().unwrap();
        let mib = mib.min(total);
        while *left < mib {
            left = budget.1.wait(left).unwrap();
        }
        *left -= mib;
        Slot { budget, mib }
    }

    /// `f`'s result, the share held while it runs.
    fn run<T>(self, f: impl FnOnce() -> T) -> T {
        f()
    }
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        *self.budget.0.lock().unwrap() += self.mib;
        self.budget.1.notify_all();
    }
}

/// ptxas run with `args` on `ptx` (from its standard input): its first error line, if it rejects it.
fn run_ptxas(args: &[String], ptx: &str) -> Result<Option<String>, Box<dyn std::error::Error>> {
    use std::process::{Command, Stdio};
    let mut c = Command::new("ptxas")
        .args(args)
        .arg("/dev/stdin")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    let mut stdin = c.stdin.take().unwrap();
    let (out, written) = std::thread::scope(|s| {
        let send = s.spawn(move || stdin.write_all(ptx.as_bytes()));
        let out = c.wait_with_output();
        (out, send.join().unwrap())
    });
    let out = out?;
    if out.status.success() {
        written?;
        return Ok(None);
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Ok(Some(err.lines().find(|l| l.contains("error")).unwrap_or("ptxas failed").to_string()))
}

/// A kernel with the name of its file and its code object's image.
type Job<'a> = (&'a str, std::sync::Arc<zlocm_loader::kernel::Image>, zlocm_loader::kernel::Kernel);

/// Every kernel of `files`.
fn kernels_of<'a>(files: &[&'a str]) -> Result<Vec<Job<'a>>, Box<dyn std::error::Error>> {
    let mut jobs = Vec::new();
    for f in files {
        for co in objects(Path::new(f))? {
            let image = std::sync::Arc::new(zlocm_loader::kernel::image(&co.data)?);
            for k in zlocm_loader::kernel::kernels(&co.data)? {
                jobs.push((*f, image.clone(), k));
            }
        }
    }
    Ok(jobs)
}

/// Threads to work on: `ZLOCM_THREADS`, or one per core.
fn threads() -> usize {
    std::env::var("ZLOCM_THREADS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
}

/// ptxas's first error for `ptx`, if it rejects it.
fn ptxas(ptx: &str) -> Result<Option<String>, Box<dyn std::error::Error>> {
    run_ptxas(&["-arch=sm_86".into(), "-o".into(), "/dev/null".into()], ptx)
}

/// The PTX line number and the error without it, for counting equal errors together.
fn ptx_diagnostic(line: &str) -> (Option<usize>, &str) {
    let Some((_, rest)) = line.split_once(", line ") else { return (None, line.trim()) };
    let Some((number, error)) = rest.split_once(';') else { return (None, line.trim()) };
    (number.trim().parse().ok(), error.trim())
}

fn ptx_location<'a>(error: &str, ptx: &'a str) -> Option<(usize, &'a str)> {
    let line = ptx_diagnostic(error).0?;
    let text = ptx.lines().nth(line.checked_sub(1)?)?;
    let (_, location) = text.rsplit_once(" // AMD ")?;
    Some((line, location))
}

fn coverage(files: &[&str], assemble: bool) -> Res {
    let profile = arch()?;
    let verbose = std::env::var_os("ZLOCM_VERBOSE").is_some();
    let start = std::time::Instant::now();
    // Every kernel with its code object's image, translated on all cores.
    let jobs = kernels_of(files)?;
    let next = std::sync::atomic::AtomicUsize::new(0);
    let total = ptxas_budget();
    let budget = (Mutex::new(total), std::sync::Condvar::new());
    // Per kernel: the seconds its translation took, its PTX size and what stopped it (None: translated).
    let results = Mutex::new(Vec::<(f64, usize, String, Option<String>)>::new());
    let threads = threads();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some((f, image, k)) = jobs.get(n) else { break };
                    let t = std::time::Instant::now();
                    let r = zlocm_ptx::translate(k, image, profile, 86);
                    let secs = t.elapsed().as_secs_f64();
                    let (size, why) = match r {
                        // A kernel too large to be made whole is checked by `precompile`, which compiles its parts.
                        Ok(m) if m.ptx.is_empty() => (m.parts.iter().map(String::len).sum(), None),
                        Ok(m) if assemble => {
                            match Slot::take(&budget, total, ptxas_mib(m.ptx.len())).run(|| ptxas(&m.ptx)) {
                                Ok(None) => (m.ptx.len(), None),
                                Ok(Some(e)) => {
                                    if verbose {
                                        eprintln!("{f}: {}: {e}", k.name);
                                        // Keep the normal PTX check unmodified. Retry a rejected kernel with locations
                                        // only for the diagnostic, since generated comments can affect split thresholds.
                                        if let Ok(located) = zlocm_ptx::translate_with_locations(k, image, profile, 86)
                                            && !located.ptx.is_empty()
                                            && let Ok(Some(error)) =
                                                Slot::take(&budget, total, ptxas_mib(located.ptx.len()))
                                                    .run(|| ptxas(&located.ptx))
                                            && ptx_diagnostic(&error).1 == ptx_diagnostic(&e).1
                                            && let Some((line, source)) = ptx_location(&error, &located.ptx)
                                        {
                                            eprintln!(
                                                "{f}: {}: annotated PTX line {line} comes from AMD {source}",
                                                k.name
                                            );
                                        }
                                    }
                                    (m.ptx.len(), Some(format!("ptxas: {}", ptx_diagnostic(&e).1)))
                                }
                                Err(e) => (m.ptx.len(), Some(format!("ptxas did not run: {e}"))),
                            }
                        }
                        Ok(m) => (m.ptx.len(), None),
                        Err(e) => {
                            // The reason without where it happened.
                            let e = e.to_string();
                            if verbose {
                                eprintln!("{f}: {}: {e}", k.name);
                            }
                            let e = e.split(" (at ").next().unwrap_or(&e);
                            let e = e.split(" at 0x").next().unwrap_or(e).to_string();
                            (0, Some(e))
                        }
                    };
                    results.lock().unwrap().push((secs, size, k.name.clone(), why));
                }
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    let mut failed = BTreeMap::<String, usize>::new();
    for r in &results {
        if let Some(why) = &r.3 {
            *failed.entry(why.clone()).or_default() += 1;
        }
    }
    let total = results.len();
    let ok = total - failed.values().sum::<usize>();
    println!("{ok} of {total} kernels translate ({:.1} s on {threads} threads)", start.elapsed().as_secs_f64());
    let mut by_count: Vec<_> = failed.into_iter().collect();
    by_count.sort_by_key(|e| std::cmp::Reverse(e.1));
    for (why, n) in by_count {
        println!("{n:8}  {why}");
    }
    if verbose {
        // Where the time goes: the slowest translations, with their PTX size.
        results.sort_by(|a, b| b.0.total_cmp(&a.0));
        let all: f64 = results.iter().map(|r| r.0).sum();
        let top: f64 = results.iter().take(100).map(|r| r.0).sum();
        eprintln!("translation {all:.1} s in all, the slowest 100 kernels {top:.1} s");
        for (lo, hi) in [(0.0, 0.01), (0.01, 0.1), (0.1, 1.0), (1.0, 10.0), (10.0, f64::MAX)] {
            let r: Vec<_> = results.iter().filter(|r| lo <= r.0 && r.0 < hi).collect();
            let secs: f64 = r.iter().map(|r| r.0).sum();
            eprintln!("  {lo:5} s and up: {:6} kernels, {secs:8.1} s", r.len());
        }
        eprintln!("the slowest:");
        for (t, size, name, _) in results.iter().take(15) {
            eprintln!("{t:8.3} s {:8} KiB  {name}", size / 1024);
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-tools/main.rs"]
mod tests;

type Res = Result<(), Box<dyn std::error::Error>>;

/// ptxas's version (major, minor), from `ptxas --version`'s "release X.Y".
fn ptxas_version() -> Result<(u32, u32), Box<dyn std::error::Error>> {
    let out = std::process::Command::new("ptxas").arg("--version").output()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let release = text.split("release ").nth(1).ok_or("no release in ptxas --version")?;
    let (major, rest) = release.split_once('.').ok_or("bad ptxas version")?;
    let minor: String = rest.chars().take_while(char::is_ascii_digit).collect();
    Ok((major.parse()?, minor.parse()?))
}

/// `ptx` compiled by `ptxas -c` for `sm_<sm>` to a relocatable cubin.
fn ptxas_object(ptx: &str, sm: u32) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let out = std::env::temp_dir().join(format!(
        "zlocm-precompile-{}-{:?}.o",
        std::process::id(),
        std::thread::current().id()
    ));
    let failed = run_ptxas(&[format!("-arch=sm_{sm}"), "-c".into(), "-o".into(), out.display().to_string()], ptx);
    let object = fs::read(&out);
    let _ = fs::remove_file(&out);
    if let Some(e) = failed? {
        return Err(e.into());
    }
    Ok(object?)
}

fn precompile(files: &[&str]) -> Res {
    let profile = arch()?;
    let sm: u32 = std::env::var("ZLOCM_SM").ok().and_then(|v| v.parse().ok()).unwrap_or(86);
    let version = ptxas_version()?;
    // Functions over this many KiB of PTX are left out (the largest can take ptxas more memory than a machine has).
    let max_kib: usize = std::env::var("ZLOCM_MAX_KIB").ok().and_then(|v| v.parse().ok()).unwrap_or(usize::MAX);
    let start = std::time::Instant::now();
    // The functions, once each by content: translated on all cores.
    let jobs = kernels_of(files)?;
    let threads = threads();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let functions = Mutex::new(BTreeMap::<String, String>::new());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((_, image, k)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let Ok(m) = zlocm_ptx::translate(k, image, profile, sm) else { continue };
                    for f in m.parts.into_iter().skip(1) {
                        let key = amdhip64::cache::object_key(&f, sm, version);
                        functions.lock().unwrap().entry(key).or_insert(f);
                    }
                }
            });
        }
    });
    let functions: Vec<(String, String)> = functions
        .into_inner()
        .unwrap()
        .into_iter()
        .filter(|(key, f)| amdhip64::cache::load_object(key).is_none() && f.len() / 1024 <= max_kib)
        .collect();
    let kib: Vec<String> = functions.iter().map(|(_, f)| (f.len() / 1024).to_string()).collect();
    println!(
        "{} functions to compile ({:.1} s to find), KiB of PTX: {}",
        functions.len(),
        start.elapsed().as_secs_f64(),
        kib.join(" ")
    );
    // ZLOCM_LIST_ONLY: only list them, and write each to the directory it names, as KEY.ptx.
    if let Some(dir) = std::env::var_os("ZLOCM_LIST_ONLY") {
        for (key, f) in &functions {
            fs::write(Path::new(&dir).join(format!("{key}.ptx")), f)?;
        }
        return Ok(());
    }
    let total = ptxas_budget();
    let budget = (Mutex::new(total), std::sync::Condvar::new());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let failed = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((key, f)) = functions.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let t = std::time::Instant::now();
                    match Slot::take(&budget, total, ptxas_mib(f.len())).run(|| ptxas_object(f, sm)) {
                        Ok(o) => {
                            amdhip64::cache::store_object(key, &o);
                            println!("{key}: {} KiB of PTX in {:.1} s", f.len() / 1024, t.elapsed().as_secs_f64());
                        }
                        Err(e) => {
                            failed.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            println!("{key}: {e}");
                        }
                    }
                }
            });
        }
    });
    let failed = failed.into_inner();
    println!("done in {:.1} s, {failed} failed", start.elapsed().as_secs_f64());
    if failed > 0 { Err(format!("{failed} functions failed").into()) } else { Ok(()) }
}

#[derive(Default)]
struct Found {
    index: Vec<(String, &'static str, String)>,
    machs: BTreeMap<u8, usize>,
    errors: Vec<String>,
}

fn extract(out: &Path, list: &Path) -> Res {
    let paths: Vec<PathBuf> = fs::read_to_string(list)?.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect();
    let found = Mutex::new(Found::default());
    let next = Mutex::new(0usize);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = {
                        let mut n = next.lock().unwrap();
                        *n += 1;
                        *n - 1
                    };
                    let Some(path) = paths.get(i) else { break };
                    let r = fs::read(path)
                        .map_err(|e| e.to_string())
                        .and_then(|b| zlocm_loader::extract(&b).map_err(|e| e.to_string()));
                    let cos = match r {
                        Ok(c) => c,
                        Err(e) => {
                            found.lock().unwrap().errors.push(format!("{}: {e}", path.display()));
                            continue;
                        }
                    };
                    for co in cos {
                        let mut f = found.lock().unwrap();
                        *f.machs.entry(co.mach).or_default() += 1;
                        let Some(p) = co.profile() else { continue };
                        let mut h = DefaultHasher::new();
                        co.data.hash(&mut h);
                        let hash = format!("{:016x}", h.finish());
                        f.index.push((hash.clone(), p.name, path.display().to_string()));
                        drop(f);
                        let file = out.join(p.name).join(format!("{hash}.co"));
                        if !file.exists() {
                            let _ = fs::create_dir_all(file.parent().unwrap());
                            let _ = fs::write(&file, &co.data);
                        }
                    }
                }
            });
        }
    });
    let mut f = found.into_inner().unwrap();
    f.index.sort();
    let mut idx = fs::File::create(out.join("index.tsv"))?;
    for (h, a, src) in &f.index {
        writeln!(idx, "{h}\t{a}\t{src}")?;
    }
    let mut m = fs::File::create(out.join("machs.tsv"))?;
    for (mach, n) in &f.machs {
        writeln!(m, "0x{mach:02x}\t{n}")?;
    }
    for e in &f.errors {
        eprintln!("skipped {e}");
    }
    let unique: BTreeSet<_> = f.index.iter().map(|(h, a, _)| (a, h)).collect();
    eprintln!("{} files, {} code objects of known archs ({} unique)", paths.len(), f.index.len(), unique.len());
    Ok(())
}
