//! `cargo xtask gen rocsolver-log SRC`: the table of zlocm-rocsolver's logger, from rocSOLVER's sources (SRC: a
//! checkout's rocsolver/library/src, ROCm 7.2.4).
//!
//! Writes:
//!
//!   crates/zlocm-rocsolver/src/log/logtab.rs
//!                                       for each typed function (keyed by its single-precision, 32-bit name: the
//!                                       double and `_64` forms log alike), the rocsolver-bench name and arguments of
//!                                       its impl's ROCSOLVER_ENTER_TOP and the name and arguments of the
//!                                       ROCSOLVER_ENTER of the template the impl calls, each argument a parameter of
//!                                       the exported function or a constant (traced through the impl's and the
//!                                       template's parameters, the impl's locals and the template's defaults).

use crate::util::{die, re, read, root, write};
use std::collections::BTreeMap;
use std::path::Path;

/// A logged value: ("p", parameter) or ("c", constant).
type Val = (&'static str, String);
/// A logged argument: (key, value).
type Pair = (String, Val);

fn strip_comments(s: &str) -> String {
    let s = re(r"//[^\n]*").replace_all(s, "");
    re(r"(?s)/\*.*?\*/").replace_all(&s, "").into_owned()
}

/// The index after the parenthesis closing the one at `i`.
fn balanced(s: &[u8], i: usize) -> usize {
    let mut d = 0;
    for (j, &c) in s.iter().enumerate().skip(i) {
        if c == b'(' {
            d += 1;
        } else if c == b')' {
            d -= 1;
            if d == 0 {
                return j + 1;
            }
        }
    }
    die("unbalanced parentheses")
}

/// Splits on the commas outside brackets.
fn split_args(s: &str) -> Vec<String> {
    let (mut out, mut d, mut cur) = (Vec::new(), 0i32, String::new());
    for c in s.chars() {
        match c {
            '(' | '<' | '[' | '{' => d += 1,
            ')' | '>' | ']' | '}' => d -= 1,
            _ => {}
        }
        if c == ',' && d == 0 {
            out.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// A parameter declaration's name and default.
fn param(p: &str) -> (String, Option<String>) {
    let (decl, default) = match p.split_once('=') {
        Some((d, v)) => (d, Some(v.trim().to_string())),
        None => (p, None),
    };
    let name = re(r"(\w+)\s*(\[\])?$").captures(decl.trim()).map(|c| c[1].to_string()).unwrap_or_default();
    (name, default)
}

/// The braced body starting at the first `{` from `i`.
fn body_at(s: &str, i: usize) -> Option<&str> {
    let j = i + s[i..].find('{')?;
    let mut d = 0;
    for (k, c) in s[j..].char_indices() {
        if c == '{' {
            d += 1;
        } else if c == '}' {
            d -= 1;
            if d == 0 {
                return Some(&s[j..j + k + 1]);
            }
        }
    }
    None
}

/// The parameter list opening at `open` (its `(`): the parameters and the index after the list.
fn params_at(s: &str, open: usize) -> (Vec<(String, Option<String>)>, usize) {
    let close = balanced(s.as_bytes(), open);
    (split_args(&s[open + 1..close - 1]).iter().map(|p| param(p)).collect(), close)
}

fn squash(s: &str) -> String {
    re(r"\s+").replace_all(s, " ").into_owned()
}

/// A logging macro's arguments: its name argument and (key, expression) pairs.
fn macro_args(body: &str, name: &str) -> Option<(String, Vec<(String, String)>)> {
    let c = re(&format!(r"(?s){name}\((.*?)\);")).captures(body)?;
    let a = split_args(&squash(&c[1]));
    let pairs =
        (1..a.len().saturating_sub(1)).step_by(2).map(|k| (a[k].trim_matches('"').to_string(), a[k + 1].clone()));
    Some((a[0].clone(), pairs.collect()))
}

fn is_num(x: &str) -> bool {
    re(r"^-?\d+$").is_match(x)
}

/// An expression's value: a parameter of the exported function (through `env`), a constant, or one of `locals`.
fn resolve(v: &str, env: &BTreeMap<String, Val>, locals: &BTreeMap<String, String>) -> Option<Val> {
    let mut v = v.trim().to_string();
    for _ in 0..4 {
        v = re(r"^\((?:const )?\w+\*?\)\s*").replace(&v, "").trim().to_string();
        v = re(r"^static_cast<[^>]*>\((.*)\)$").replace(&v, "$1").trim().to_string();
        if let Some(x) = env.get(&v) {
            return Some(x.clone());
        }
        if is_num(&v) || v == "true" || v == "false" {
            return Some(("c", v));
        }
        match locals.get(&v) {
            Some(l) => v = l.clone(),
            None => break,
        }
    }
    None
}

struct Template {
    params: Vec<(String, Option<String>)>,
    /// Its ROCSOLVER_ENTER's name and arguments; None for an overload forwarding to another template.
    enter: Option<(String, Vec<(String, String)>)>,
    body: String,
}

struct Impl {
    params: Vec<String>,
    body: String,
}

/// The logging template a call of `name` with arguments `args` (expressions of the caller) reaches, and its arguments
/// (defaults filled): an overload with a ROCSOLVER_ENTER, else one forwarding to another template, followed.
fn template_called<'a>(
    templates: &'a BTreeMap<String, Vec<Template>>,
    name: &str,
    mut args: Vec<String>,
) -> Option<(&'a Template, Vec<String>)> {
    for _ in 0..4 {
        let fits = |x: &&Template| {
            x.params.iter().filter(|p| p.1.is_none()).count() <= args.len() && args.len() <= x.params.len()
        };
        let cands = templates.get(name)?;
        let tp = cands.iter().filter(|t| t.enter.is_some()).find(fits).or_else(|| cands.iter().find(fits))?;
        args.extend(tp.params[args.len()..].iter().map(|p| p.1.clone().unwrap_or_default()));
        if tp.enter.is_some() {
            return Some((tp, args));
        }
        // the forwarded call, its arguments in the caller's terms
        let c = re(r"(rocsolver_\w+_template)\s*(<[^;(]*?>)?\s*\(").captures(&tp.body)?;
        if c[1] != *name {
            return None;
        }
        let open = c.get(0).unwrap().end() - 1;
        let inner = split_args(&tp.body[open + 1..balanced(tp.body.as_bytes(), open) - 1]);
        args = inner
            .iter()
            .map(|a| match tp.params.iter().position(|p| p.0 == a.trim()) {
                Some(i) => args[i].clone(),
                None => a.clone(),
            })
            .collect();
    }
    None
}

/// One exported function's entry: (bench name, bench arguments, the template's name and arguments).
type Entry = (String, Vec<Pair>, Option<(String, Vec<Pair>)>);

fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<_> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|e| e == "cpp" || e == "hpp") {
            out.push((p.display().to_string(), strip_comments(&read(&p))));
        }
    }
}

fn entries(src: &Path) -> BTreeMap<String, Entry> {
    let mut files = Vec::new();
    sources(src, &mut files);
    let mut templates: BTreeMap<String, Vec<Template>> = BTreeMap::new();
    let mut impls: BTreeMap<String, Vec<Impl>> = BTreeMap::new();
    for (_, s) in &files {
        for m in re(r"rocblas_status\s+(rocsolver_\w+_template)\s*\(").captures_iter(s) {
            let (params, end) = params_at(s, m.get(0).unwrap().end() - 1);
            let Some(b) = body_at(s, end) else { continue };
            let enter = macro_args(b, "ROCSOLVER_ENTER").map(|(n, pairs)| (n.trim_matches('"').to_string(), pairs));
            templates.entry(m[1].to_string()).or_default().push(Template { params, enter, body: b.to_string() });
        }
    }
    for (f, s) in &files {
        if !f.ends_with(".cpp") {
            continue;
        }
        for m in re(r"rocblas_status\s+(rocsolver_\w+_impl)\s*\(").captures_iter(s) {
            let (params, end) = params_at(s, m.get(0).unwrap().end() - 1);
            let Some(b) = body_at(s, end) else { continue };
            if b.contains("ROCSOLVER_ENTER_TOP") {
                let params = params.into_iter().map(|p| p.0).collect();
                impls.entry(m[1].to_string()).or_default().push(Impl { params, body: b.to_string() });
            }
        }
    }
    let mut out = BTreeMap::new();
    for (f, s) in &files {
        if !f.ends_with(".cpp") {
            continue;
        }
        for m in re(r"rocblas_status\s+(rocsolver_[sdcz]\w+)\s*\(").captures_iter(s) {
            let name = m[1].to_string();
            if name.ends_with("_impl") || name.ends_with("_template") {
                continue;
            }
            let (eparams, end) = params_at(s, m.get(0).unwrap().end() - 1);
            let eparams: Vec<String> = eparams.into_iter().map(|p| p.0).collect();
            let Some(b) = body_at(s, end) else { continue };
            let Some(c) = re(r"(rocsolver_\w+_impl)\s*(<[^;(]*?>)?\s*\(").captures(b) else { continue };
            let Some(cands) = impls.get(&c[1]) else { continue };
            let open = c.get(0).unwrap().end() - 1;
            let cargs = split_args(&b[open + 1..balanced(b.as_bytes(), open) - 1]);
            let Some(imp) = cands.iter().find(|i| i.params.len() == cargs.len()) else {
                die(&format!("{name}: no impl of {} arguments", cargs.len()))
            };
            let mut env = BTreeMap::new();
            for (p, a) in imp.params.iter().zip(&cargs) {
                let v = if eparams.contains(a) {
                    Some(("p", a.clone()))
                } else {
                    resolve(a, &BTreeMap::new(), &BTreeMap::new())
                };
                if let Some(v) = v {
                    env.insert(p.clone(), v);
                }
            }
            let complex = matches!(name.as_bytes()[10], b'c' | b'z');
            let (top, args) = macro_args(&imp.body, "ROCSOLVER_ENTER_TOP").unwrap();
            let bench_name = if top.starts_with('"') {
                top.trim_matches('"').to_string()
            } else {
                let nm = re(r"(?s)const char\* name\s*=\s*\((.*?)\);").captures(&imp.body).unwrap()[1].to_string();
                let c = re(r#"^\s*(!?)([\w<>]+)\s*\?\s*"(\w+)"\s*:\s*"(\w+)""#).captures(&nm).unwrap();
                let val = if &c[2] == "rocblas_is_complex<T>" {
                    complex
                } else {
                    env.get(&c[2]).is_some_and(|v| v.1 == "true")
                };
                if val != c[1].is_empty() { c[4].to_string() } else { c[3].to_string() }
            };
            let Some(bench) = args
                .iter()
                .map(|(k, e)| resolve(e, &env, &BTreeMap::new()).map(|v| (k.clone(), v)))
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            let mut locals = BTreeMap::new();
            for l in re(r"(\w+)\s*=\s*([^;=]+);").captures_iter(&imp.body) {
                locals.insert(l[1].to_string(), l[2].trim().to_string());
            }
            let mut trace = None;
            for t in re(r"(rocsolver_\w+_template)\s*(<[^;(]*?>)?\s*\(").captures_iter(&imp.body) {
                if t[1].contains("getMemorySize") {
                    continue;
                }
                let open = t.get(0).unwrap().end() - 1;
                let targs = split_args(&imp.body[open + 1..balanced(imp.body.as_bytes(), open) - 1]);
                let Some((tp, targs)) = template_called(&templates, &t[1], targs) else { break };
                let (tname, pairs) = tp.enter.as_ref().expect("a logging template");
                trace = pairs
                    .iter()
                    .map(|(k, e)| {
                        let i = tp.params.iter().position(|p| p.0 == e.trim())?;
                        resolve(&targs[i], &env, &locals).map(|v| (k.clone(), v))
                    })
                    .collect::<Option<Vec<_>>>()
                    .map(|line| (tname.clone(), line));
                break;
            }
            out.insert(name, (bench_name, bench, trace));
        }
    }
    out
}

/// The single-precision, 32-bit name a function logs as.
fn key(n: &str) -> String {
    let n = n.strip_suffix("_64").unwrap_or(n);
    let p = match &n[10..11] {
        "d" => "s",
        "z" => "c",
        p => p,
    };
    format!("rocsolver_{p}{}", &n[11..])
}

fn val(v: &Val) -> String {
    match v.0 {
        "p" => format!("P(\"{}\")", v.1),
        _ => format!(
            "C(\"{}\")",
            match v.1.as_str() {
                "true" => "1",
                "false" => "0",
                x => x,
            }
        ),
    }
}

fn pairs(xs: &[Pair]) -> String {
    let items: Vec<String> = xs.iter().map(|(k, v)| format!("(\"{k}\", {})", val(v))).collect();
    format!("&[{}]", items.join(", "))
}

pub fn run(args: &[&str]) {
    let [src] = args else { die("gen rocsolver-log SRC: SRC is a rocSOLVER checkout's rocsolver/library/src") };
    let mut keyed: BTreeMap<String, Entry> = BTreeMap::new();
    for (name, e) in entries(Path::new(src)) {
        let k = key(&name);
        match keyed.get(&k) {
            Some(old) if *old != e => die(&format!("{name} logs unlike {k}")),
            Some(_) => {}
            None => {
                keyed.insert(k, e);
            }
        }
    }
    let mut out = vec![
        "// Generated from rocSOLVER 7.2.4 (rocsolver/library/src) by `cargo xtask gen rocsolver-log`: for each typed"
            .to_string(),
        "// function, the rocsolver-bench name and arguments of its ROCSOLVER_ENTER_TOP and the name and arguments of the"
            .to_string(),
        "// ROCSOLVER_ENTER of the template it calls. Keyed by the single precision (s, c) and 32-bit names: d, z and the"
            .to_string(),
        "// _64 forms log as those. Do not edit by hand.".to_string(),
        String::new(),
        "use super::LogVal::{C, P};".to_string(),
        String::new(),
        "#[rustfmt::skip]".to_string(),
        "pub static TABLE: &[Entry] = &[".to_string(),
    ];
    for (name, (bench, args, trace)) in &keyed {
        let t = match trace {
            Some((t, line)) => format!("Some((\"{t}\", {}))", pairs(line)),
            None => "None".to_string(),
        };
        out.push(format!("    (\"{name}\", \"{bench}\", {}, {t}),", pairs(args)));
    }
    out.push("];".to_string());
    out.push(String::new());
    out.push("/// (function, bench name, bench arguments, the template's name and arguments).".to_string());
    out.push("pub type Entry = (".to_string());
    out.push("    &'static str,".to_string());
    out.push("    &'static str,".to_string());
    out.push("    &'static [(&'static str, super::LogVal)],".to_string());
    out.push("    Option<(&'static str, &'static [(&'static str, super::LogVal)])>,".to_string());
    out.push(");".to_string());
    write(root().join("crates/zlocm-rocsolver/src/log/logtab.rs"), &(out.join("\n") + "\n"));
}
