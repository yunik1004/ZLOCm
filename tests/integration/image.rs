//! The tests of `tests/image/` in the ROCm image `ZLOCM_IMAGE`, each run by zlocm-run on zlocm's libraries (built
//! first, once): that the image's libraries and programs find every symbol they take from a replaced library, torch
//! (smoke, operations, torch.fft, random numbers, torch.sparse, torch.linalg, rocBLAS, rocSOLVER, MIOpen, every OpInfo
//! operator: hours the first time, while their kernels compile into the cache), Triton, torch.compile,
//! torch.distributed on RCCL, aiter's kernels, sglang's decode, and C++ programs compiled with the image's clang
//! (hipSOLVER's sparse solves, hipblaslt_ext, rocALUTION, hipLink, hipRTC), torch on hipRTC, ROCm's rocminfo and an
//! HSA program on zlocm's HSA runtime, torch, amd-smi, rocm-smi and RCCL on zlocm's AMD SMI and ROCm SMI, and
//! rocprofv3's HIP trace. Without Docker, the image, an NVIDIA library a math library loads (`ZLOCM_NVIDIA_LIBS`),
//! NCCL (`ZLOCM_NCCL`) or the model (`ZLOCM_MODEL`) a test needs, it fails saying so. The tests that use the GPU take it one at a time.

#[path = "common/process.rs"]
mod process;

use process::*;
use std::process::Command;
use std::sync::OnceLock;
use zlocm_cli::Built;

/// zlocm's libraries and programs, built once per test process (`zlocm_cli::build`: `cargo build --release`, each
/// library placed under its soname in target/zlocm); fails the test when the build fails.
fn built() -> &'static Built {
    static BUILT: OnceLock<Result<Built, String>> = OnceLock::new();
    BUILT.get_or_init(zlocm_cli::build).as_ref().unwrap_or_else(|e| panic!("building zlocm failed:\n{e}"))
}

/// The ROCm image the tests run in (`ZLOCM_IMAGE`), once checked: Docker runs, the image is there, and every NVIDIA
/// library the math libraries load is found (`ZLOCM_NVIDIA_LIBS`, else the CUDA toolkit's), so that zlocm-run
/// replaces every one of them. Fails the test otherwise, saying what is missing.
fn image() -> &'static str {
    static IMAGE: OnceLock<Result<String, String>> = OnceLock::new();
    let image = IMAGE.get_or_init(|| {
        let Ok(image) = std::env::var("ZLOCM_IMAGE") else {
            return Err("ZLOCM_IMAGE is not set: set it to the ROCm image the tests run in (ROCm 7.2.4 with torch \
                        2.11; Docker with the NVIDIA container toolkit runs it)"
                .into());
        };
        match Command::new("docker").args(["image", "inspect", "--format", "ok", &image]).output() {
            Err(e) => return Err(format!("cannot run docker ({e}): install Docker with the NVIDIA container toolkit")),
            Ok(o) if !o.status.success() => {
                return Err(format!(
                    "docker has no image {image} (ZLOCM_IMAGE): pull or load it first\n{}",
                    String::from_utf8_lossy(&o.stderr)
                ));
            }
            Ok(_) => {}
        }
        let mut missing: Vec<&str> = zlocm_libs::LIBS.iter().filter_map(|l| l.missing()).collect();
        missing.sort();
        missing.dedup();
        if !missing.is_empty() {
            return Err(format!(
                "NVIDIA libraries not found: {} (in ZLOCM_NVIDIA_LIBS's directories or /usr/local/cuda/lib64): set \
                 ZLOCM_NVIDIA_LIBS to the colon-separated directories that hold them (cuDNN's and cuSPARSELt's are \
                 not in the CUDA toolkit)",
                missing.join(", ")
            ));
        }
        Ok(image)
    });
    image.as_deref().unwrap_or_else(|e| panic!("{e}"))
}

/// zlocm-run with zlocm built and the image checked (`image`): `args` before the image (`-v`, `-e`), `cmd` after
/// it, `env` set for zlocm-run.
fn zlocm_run(env: &[(&str, &str)], args: &[&str], cmd: &[&str]) -> Command {
    let image = image();
    built();
    let mut c = Command::new(env!("CARGO_BIN_EXE_zlocm-run"));
    c.current_dir(root()).envs(env.iter().copied()).args(args).arg(image).args(cmd);
    c
}

/// `tests/image/NAME.py` with `ZLOCM_LOG=off`.
fn python(name: &str) {
    let _gpu = gpu();
    let file = format!("/zlocm/tests/image/{name}.py");
    run(name, zlocm_run(&[("ZLOCM_LOG", "off")], &[], &["python", &file]));
}

/// `tests/image/NAME.cpp` compiled with the image's clang (`FLAGS` and `LIBS` added) and run.
fn cpp(name: &str, flags: &str, libs: &str) {
    let _gpu = gpu();
    let code = format!(
        "/opt/rocm/llvm/bin/clang++ -std=c++17 -O1 {flags} -I/opt/rocm/include /zlocm/tests/image/{name}.cpp \
         -L/opt/rocm/lib {libs} -Wl,-rpath,/opt/rocm/lib -o /tmp/{name} && /tmp/{name}"
    );
    run(name, zlocm_run(&[], &[], &["bash", "-c", &code]));
}

/// The value of the environment variable `var`, which names an existing path, or the test fails saying how to set it.
fn path_var(var: &str, what: &str) -> String {
    let v = std::env::var(var).unwrap_or_else(|_| panic!("{var} is not set: set it to {what}"));
    assert!(std::path::Path::new(&v).exists(), "{var}={v} does not exist: set it to {what}");
    v
}

/// Every library and program of the image that loads a library zlocm replaces finds in zlocm's build every symbol
/// it takes from the real one: the symbols it leaves undefined that the real library defines (and the C and C++
/// runtimes do not) are all exported by zlocm's, MIOpen's own programs (MIOpenDriver) included. The replaced
/// libraries' own needs are left out (zlocm's build is loaded in their place).
#[test]
fn consumers() {
    let image = image();
    let built = built();
    let names: Vec<String> = zlocm_libs::LIBS.iter().map(|l| format!("{}.so", l.stem())).collect();
    // "LIBRARY-FILE CONSUMER SYMBOL" for each symbol a consumer takes from a replaced library.
    let script = r#"
  find / -xdev -type f \( -name "*.so*" -o -perm -u+x \) 2>/dev/null | while read -r f; do
    readelf -d "$f" 2>/dev/null | sed -n "s/.*(NEEDED).*\[\(.*\)\]/\1/p" | sed "s|^|$f |"
  done > /tmp/needs
  # What the C and C++ runtimes define is taken from them, whoever else exports it too.
  for f in $(ldconfig -p | awk "/(libstdc\\+\\+|libgcc_s|libc|libm)\\.so\\.[0-9]+ \\(libc6,x86-64\\)/ {print \$NF}"); do
    nm -D --defined-only "$f" | awk "{print \$3}" | sed "s/@.*//"
  done | sort -u > /tmp/system
  for name in "$@"; do
    find / -xdev -name "$name*" -type f 2>/dev/null | while read -r lib; do
      nm -D --defined-only "$lib" | awk "{print \$3}" | sed "s/@.*//" | sort -u > /tmp/defined
      awk -v n="$name" "index(\$2, n) == 1 {print \$1}" /tmp/needs | sort -u | while read -r user; do
        [ "$user" = "$lib" ] && continue
        nm -D --undefined-only "$user" 2>/dev/null | awk "{print \$2}" | sed "s/@.*//" | sort -u |
          comm -12 - /tmp/defined | comm -23 - /tmp/system | sed "s|^|$lib $user |"
      done
    done
  done"#;
    let mut cmd = Command::new("docker");
    cmd.args(["run", "--rm", "--entrypoint", "bash", image, "-c", script, "check"]).args(&names);
    let needed = run("consumers", cmd);
    let mut exported = std::collections::HashMap::new();
    let mut bad = Vec::new();
    let mut count = 0;
    for line in needed.lines() {
        let mut w = line.split_whitespace();
        let (Some(lib), Some(user), Some(symbol)) = (w.next(), w.next(), w.next()) else { continue };
        let user_path = std::path::Path::new(user);
        if zlocm_libs::lib_of(user_path).is_some() {
            continue;
        }
        let lib = zlocm_libs::lib_of(std::path::Path::new(lib)).unwrap();
        let ours = exported.entry(lib.soname).or_insert_with(|| {
            let out = Command::new("nm").args(["-D", "--defined-only"]).arg(built.lib(lib)).output().unwrap();
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .filter_map(|l| {
                    let w: Vec<&str> = l.split_whitespace().collect();
                    (w.len() == 3 && w[1] != "A").then(|| w[2].split('@').next().unwrap().to_string())
                })
                .collect::<std::collections::HashSet<String>>()
        });
        count += 1;
        if !ours.contains(symbol) {
            bad.push(format!("{user} takes {symbol} from {lib}: not exported", lib = lib.soname));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    println!("consumers ok: {count} symbols taken from replaced libraries");
}

#[test]
fn torch_smoke() {
    python("torch_smoke");
}

#[test]
fn torch_ops() {
    python("torch_ops");
}

#[test]
fn torch_soak() {
    python("torch_soak");
}

#[test]
fn torch_fft() {
    python("torch_fft");
}

/// zlocm's librocfft against ROCm's own beside it (`tests/image/rocfft_real.py`).
#[test]
fn rocfft_real() {
    python("rocfft_real");
}

#[test]
fn torch_rand() {
    python("torch_rand");
}

/// zlocm's librocrand against the image's own, bit for bit: tests/image/rocrand_bits.cpp (built with the image's
/// clang) runs once on zlocm's librocrand and once on the image's (`ZLOCM_KEEP`), whose gfx950 kernels zlocm
/// translates, and every line of its standard output (each case's status and output hash) must be the same.
#[test]
fn rocrand_bits() {
    let _gpu = gpu();
    let code = "/opt/rocm/llvm/bin/clang++ -std=c++17 -O1 -D__HIP_PLATFORM_AMD__ -I/opt/rocm/include \
                /zlocm/tests/image/rocrand_bits.cpp -L/opt/rocm/lib -lrocrand -lamdhip64 -Wl,-rpath,/opt/rocm/lib \
                -o /tmp/rocrand_bits && /tmp/rocrand_bits";
    let run = |what: &str, env: &[(&str, &str)]| {
        let mut env = env.to_vec();
        env.push(("ZLOCM_LOG", "off"));
        let out = zlocm_run(&env, &["-e", "ROCRAND_BITS_DUMP"], &["bash", "-c", code]).output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(
            out.status.success(),
            "rocrand_bits on {what} failed ({}):\n{stdout}{}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
        stdout
    };
    let zlocm = run("zlocm's librocrand", &[]);
    let real = run("the image's librocrand", &[("ZLOCM_KEEP", "librocrand.so.1"), ("ZLOCM_ARCH", "gfx950")]);
    let differ: Vec<String> =
        zlocm.lines().zip(real.lines()).filter(|(a, b)| a != b).map(|(a, b)| format!("< {a}\n> {b}")).collect();
    assert!(
        differ.is_empty() && zlocm.lines().count() == real.lines().count(),
        "rocRAND bit for bit: cases that differ (zlocm's line, then the image's):\n{}\n({} and {} lines)",
        differ.join("\n"),
        zlocm.lines().count(),
        real.lines().count()
    );
    println!("rocRAND bit for bit: {} cases the same", real.lines().count());
}

/// hipSPARSELt's algorithm configurations as the image's: tests/image/hipsparselt_configs.cpp (built with the image's
/// hipcc) prints, for every matmul type rocSPARSELt has, both structured sides, both orders, all transposes and
/// several sizes, `CONFIG_MAX_ID` and the statuses of setting configuration ids, once on zlocm's libhipsparselt and
/// once on the image's (`ZLOCM_KEEP`). Every line is the image's, the 8-bit matmuls cuSPARSELt refuses included
/// (zlocm runs those on its own kernels).
#[test]
fn hipsparselt_configs() {
    let _gpu = gpu();
    let code = "/opt/rocm/bin/hipcc -O1 /zlocm/tests/image/hipsparselt_configs.cpp -lhipsparselt -o /tmp/hipsparselt_configs \
                && /tmp/hipsparselt_configs";
    let run = |what: &str, env: &[(&str, &str)]| {
        let mut env = env.to_vec();
        env.push(("ZLOCM_LOG", "off"));
        let out = zlocm_run(&env, &[], &["bash", "-c", code]).output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(
            out.status.success(),
            "hipsparselt_configs on {what} failed ({}):\n{stdout}{}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
        stdout
    };
    let zlocm = run("zlocm's libhipsparselt", &[]);
    let real = run("the image's libhipsparselt", &[("ZLOCM_KEEP", "libhipsparselt.so.0"), ("ZLOCM_ARCH", "gfx950")]);
    assert_eq!(zlocm.lines().count(), real.lines().count(), "the same problems");
    let differ: Vec<String> =
        zlocm.lines().zip(real.lines()).filter(|(z, r)| z != r).map(|(z, r)| format!("{z}\n  image: {r}")).collect();
    assert!(differ.is_empty(), "{} lines differ (zlocm's, then the image's):\n{}", differ.len(), differ.join("\n"));
    println!("hipSPARSELt configurations: all {} problems the same", real.lines().count());
}

#[test]
fn torch_sparse() {
    python("torch_sparse");
}

#[test]
fn torch_linalg() {
    python("torch_linalg");
}

#[test]
fn torch_rocsolver() {
    python("torch_rocsolver");
}

/// The image's own librocsolver (`ZLOCM_KEEP`, its kernels translated) on zlocm's librocblas: rocSOLVER's calls of
/// rocBLAS's internal C++ templates (`rocblas_internal_*`, by their mangled names), checked against numpy.
#[test]
fn rocsolver_on_rocblas() {
    let _gpu = gpu();
    let cmd = zlocm_run(
        &[("ZLOCM_LOG", "off"), ("ZLOCM_KEEP", "librocsolver.so.0")],
        &[],
        &["python", "/zlocm/tests/image/rocsolver_on_rocblas.py"],
    );
    run("rocsolver_on_rocblas", cmd);
}

#[test]
fn torch_miopen() {
    python("torch_miopen");
}

#[test]
fn torch_rocblas() {
    let _gpu = gpu();
    let code = r#"python /zlocm/tests/image/torch_rocblas.py 2>&1 |
        grep -v '^├──unsupported id='; exit ${PIPESTATUS[0]}"#;
    let cmd = zlocm_run(
        &[("ZLOCM_LOG", "off")],
        &["-e", "TORCH_BLAS_PREFER_HIPBLASLT=0", "-e", "PYTORCH_TUNABLEOP_VERBOSE=3"],
        &["bash", "-c", code],
    );
    let out = run("torch_rocblas", cmd);
    // TunableOp describes an instance after successfully profiling a candidate, even when the default wins.
    assert!(
        out.lines().any(|line| line.contains("Gemm_Rocblas_") && line.contains("instance id=")),
        "TunableOp did not profile a rocBLAS candidate"
    );
}

/// Every OpInfo operator, each result a line of target/opinfo.jsonl.
#[test]
fn torch_opinfo() {
    let _gpu = gpu();
    let log = root().join("target/opinfo.jsonl");
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    std::fs::write(&log, "").unwrap();
    let mount = format!("{}:/zlocm/opinfo.jsonl", log.display());
    let code = "cd /tmp && PYTHONPATH=/zlocm/tests/image/stubs python /zlocm/tests/image/torch_opinfo.py \
                --log /zlocm/opinfo.jsonl";
    run("torch_opinfo", zlocm_run(&[("ZLOCM_LOG", "off")], &["-v", &mount], &["bash", "-c", code]));
}

#[test]
fn triton_ops() {
    let _gpu = gpu();
    run("triton_ops", zlocm_run(&[], &[], &["bash", "-c", "cd /tmp && python /zlocm/tests/image/triton_ops.py"]));
}

#[test]
fn torch_compile() {
    let _gpu = gpu();
    let code = r#"cd /tmp && python /zlocm/tests/image/torch_compile.py 2>&1 |
        grep -vE "^(E[0-9]+ .*select_algorithm|  triton_|Autotune|AUTOTUNE|SingleProcess|\{)"; exit ${PIPESTATUS[0]}"#;
    run("torch_compile", zlocm_run(&[], &[], &["bash", "-c", code]));
}

/// torch.distributed on RCCL: needs the host's NCCL, which zlocm-run mounts from `ZLOCM_NCCL`.
#[test]
fn torch_rccl() {
    path_var("ZLOCM_NCCL", "the host's libnccl.so.2 (e.g. the nvidia-nccl-cu13 wheel's)");
    let _gpu = gpu();
    run("torch_rccl", zlocm_run(&[], &[], &["python", "-W", "ignore", "/zlocm/tests/image/torch_rccl.py"]));
}

/// aiter's kernels; its modules (built at first use, minutes each) kept in target/aiter-jit.
#[test]
fn aiter_asm() {
    let _gpu = gpu();
    let jit = root().join("target/aiter-jit");
    std::fs::create_dir_all(&jit).unwrap();
    let mount = format!("{}:/aiterjit", jit.display());
    let code =
        r#"cd /tmp && python /zlocm/tests/image/aiter_asm.py 2>&1 | grep -v "^\[aiter\]"; exit ${PIPESTATUS[0]}"#;
    let cmd =
        zlocm_run(&[("ZLOCM_LOG", "off")], &["-v", &mount, "-e", "AITER_JIT_DIR=/aiterjit"], &["bash", "-c", code]);
    run("aiter_asm", cmd);
}

/// sglang's decode of the Hugging Face model `ZLOCM_MODEL` names, each of its files mounted as what it links to (a
/// snapshot's files are links into ../../blobs).
#[test]
fn sglang_decode() {
    let model = path_var("ZLOCM_MODEL", "a Hugging Face model's directory (a small one: Qwen2.5-0.5B-Instruct)");
    let mut args = Vec::new();
    for f in std::fs::read_dir(&model).unwrap() {
        let f = f.unwrap();
        let real = std::fs::canonicalize(f.path()).unwrap();
        args.push("-v".to_string());
        args.push(format!("{}:/zlocm/model/{}:ro", real.display(), f.file_name().to_string_lossy()));
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let _gpu = gpu();
    let code = "cd /tmp && python /zlocm/tests/image/sglang_decode.py /zlocm/model";
    run("sglang_decode", zlocm_run(&[("ZLOCM_LOG", "off")], &args, &["bash", "-c", code]));
}

#[test]
fn hipsolver_sparse() {
    cpp("hipsolver_sparse", "-D__HIP_PLATFORM_AMD__", "-lhipsolver -lhipsparse -lamdhip64");
}

#[test]
fn hipblaslt_ext() {
    cpp("hipblaslt_ext", "-D__HIP_PLATFORM_AMD__", "-lhipblaslt -lamdhip64");
}

#[test]
fn rocalution_solve() {
    cpp("rocalution_solve", "", "-lrocalution");
}

/// hipLink as `arch`: device code compiled by the image's hipcc to AMD's SPIR-V, bundled and plain, linked by
/// `hipLinkComplete` (and a bitcode file, which hipLink refuses as AMD's does).
fn hip_link(arch: &str) {
    let _gpu = gpu();
    let code = format!(
        "set -e; cd /tmp
         spirv='/opt/rocm/bin/hipcc -O3 --cuda-device-only -c --offload-arch=amdgcnspirv'
         $spirv -o scale.spv /zlocm/tests/image/hip_link_spirv.hip
         $spirv --no-gpu-bundle-output -o scale.plain.spv /zlocm/tests/image/hip_link_spirv.hip
         /opt/rocm/bin/hipcc -O3 -fgpu-rdc --cuda-device-only -emit-llvm -c --offload-arch={arch} -o kernel.bc \
           /zlocm/tests/image/hip_link_kernel.hip
         /opt/rocm/bin/hipcc -O1 -o hip_link /zlocm/tests/image/hip_link.cpp
         ./hip_link scale.spv scale.plain.spv kernel.bc"
    );
    run(&format!("hip_link {arch}"), zlocm_run(&[("ZLOCM_ARCH", arch)], &[], &["bash", "-c", &code]));
}

#[test]
fn hip_link_gfx950() {
    hip_link("gfx950");
}

#[test]
fn hip_link_gfx1250() {
    hip_link("gfx1250");
}

/// hipRTC as `arch` (tests/image/hiprtc.cpp): source compiled for the current device, name expressions, a compile
/// error's log, bitcode linked by hiprtcLink*, and libamdhip64's precompiled headers.
fn hiprtc(arch: &str) {
    let _gpu = gpu();
    let code = "/opt/rocm/llvm/bin/clang++ -std=c++17 -O1 -D__HIP_PLATFORM_AMD__ -I/opt/rocm/include \
                /zlocm/tests/image/hiprtc.cpp -L/opt/rocm/lib -lhiprtc -lamdhip64 -Wl,-rpath,/opt/rocm/lib \
                -o /tmp/hiprtc && /tmp/hiprtc";
    run(&format!("hiprtc {arch}"), zlocm_run(&[("ZLOCM_ARCH", arch)], &[], &["bash", "-c", code]));
}

#[test]
fn hiprtc_gfx950() {
    hiprtc("gfx950");
}

#[test]
fn hiprtc_gfx1250() {
    hiprtc("gfx1250");
}

/// torch's runtime compilation (jiterator, `torch.cuda._compile_kernel`) on zlocm's hipRTC; with the image's own
/// rocFFT kept (`ZLOCM_KEEP`), torch.fft's kernels compiled by rocFFT through hipRTC.
#[test]
fn torch_rtc() {
    let _gpu = gpu();
    let env = [("ZLOCM_LOG", "off"), ("ZLOCM_KEEP", "libhipfft.so.0 librocfft.so.0")];
    let cmd = ["env", "ZLOCM_ROCFFT_RTC=1", "python", "/zlocm/tests/image/torch_rtc.py"];
    run("torch_rtc", zlocm_run(&env, &[], &cmd));
}

/// torch's device queries (memory, utilization, temperature, power, clocks, UUID) through AMD SMI's Python package on
/// zlocm's libamd_smi (`smi_torch.py`). ROCm keeps the package outside torch's environment.
#[test]
fn smi_torch() {
    let _gpu = gpu();
    let cmd = ["env", "PYTHONPATH=/opt/rocm/share/amd_smi", "python", "/zlocm/tests/image/smi_torch.py"];
    run("smi_torch", zlocm_run(&[("ZLOCM_LOG", "off")], &[], &cmd));
}

/// The amd-smi and rocm-smi tools on zlocm's libamd_smi and librocm_smi64 (`smi_cli.sh`).
#[test]
fn smi_cli() {
    let _gpu = gpu();
    let out = run("smi_cli", zlocm_run(&[], &[], &["bash", "/zlocm/tests/image/smi_cli.sh"]));
    assert!(out.lines().any(|l| l == "ok"), "smi_cli.sh did not print ok");
}

/// RCCL's ROCm SMI queries (rocm_smi_wrap.cc's) on zlocm's librocm_smi64, then a one-rank communicator's
/// initialization on zlocm's librccl (`smi_rccl.py`): needs the host's NCCL, which zlocm-run mounts from `ZLOCM_NCCL`.
#[test]
fn smi_rccl() {
    path_var("ZLOCM_NCCL", "the host's libnccl.so.2 (e.g. the nvidia-nccl-cu13 wheel's)");
    let _gpu = gpu();
    run("smi_rccl", zlocm_run(&[("ZLOCM_LOG", "off")], &[], &["python", "/zlocm/tests/image/smi_rccl.py"]));
}

/// ROCm's own rocminfo (the image's, which zlocm-run covers with zlocm's: copied out of the image first) on zlocm's
/// libhsa-runtime64: it lists the CPU agent and a gfx950 GPU agent with its pools and ISA. `HSA_ENABLE_DTIF=1` makes
/// it skip its check of the KFD driver.
#[test]
fn hsa_rocminfo() {
    let _gpu = gpu();
    let image = image();
    let real = root().join("target/zlocm/rocminfo-rocm");
    let mut cat = Command::new("docker");
    cat.args(["run", "--rm", "--entrypoint", "cat", image, "/opt/rocm/bin/rocminfo"]);
    let o = cat.output().unwrap_or_else(|e| panic!("docker: {e}"));
    assert!(o.status.success(), "copying rocminfo out of the image: {}", String::from_utf8_lossy(&o.stderr));
    std::fs::create_dir_all(real.parent().unwrap()).unwrap();
    std::fs::write(&real, o.stdout).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mount = format!("{}:/zlocm/bin/rocminfo-rocm:ro", real.display());
    let out =
        run("rocminfo", zlocm_run(&[], &["-v", &mount, "-e", "HSA_ENABLE_DTIF=1"], &["/zlocm/bin/rocminfo-rocm"]));
    for want in ["Device Type:             CPU", "Device Type:             GPU", "Name:                    gfx950"] {
        assert!(out.contains(want), "rocminfo prints no \"{want}\"");
    }
    assert!(out.contains("amdgcn-amd-amdhsa--gfx950"), "rocminfo prints no gfx950 ISA");
    assert!(out.contains("*** Done ***"), "rocminfo did not finish");
}

/// An HSA program compiled with the image's clang (`hsa_dispatch.c`): loads `hsa_add.hip` compiled for gfx950,
/// dispatches it through an AQL queue and waits on its completion signal, then a barrier-AND packet, an asynchronous
/// copy after a dependency, a fill and the system timestamp, on zlocm's libhsa-runtime64.
#[test]
fn hsa_dispatch() {
    let _gpu = gpu();
    let code = "set -e; cd /tmp
         /opt/rocm/llvm/bin/clang -x hip --offload-arch=gfx950 --cuda-device-only --no-gpu-bundle-output \
           --rocm-path=/opt/rocm -O2 -o hsa_add.co /zlocm/tests/image/hsa_add.hip
         /opt/rocm/llvm/bin/clang -O1 -I/opt/rocm/include /zlocm/tests/image/hsa_dispatch.c -L/opt/rocm/lib \
           -lhsa-runtime64 -Wl,-rpath,/opt/rocm/lib -o hsa_dispatch
         ./hsa_dispatch hsa_add.co";
    let out = run("hsa_dispatch", zlocm_run(&[], &[], &["bash", "-c", code]));
    assert!(out.lines().any(|l| l == "ok"), "hsa_dispatch did not print ok");
}

/// rocprofv3's HIP API trace of a program compiled by the image's hipcc (`hip_trace.hip`): rocprofiler-sdk gets
/// libamdhip64's dispatch tables through rocprofiler-register and wraps their entries, so the program's runtime
/// calls and its compiler-table calls (the `<<<>>>` launch's) are in the trace. rocprofiler-sdk needs libdw.so.1,
/// which the ROCm 7.2.4 image lacks: the test installs Ubuntu's libdw1t64 in its container first (apt, network).
#[test]
fn hip_trace() {
    let _gpu = gpu();
    let code = "set -e; cd /tmp
        if ! ldconfig -p | grep -q libdw.so.1; then
          (apt-get update -qq && apt-get install -y -qq libdw1t64) > apt.log 2>&1 ||
            { cat apt.log; echo 'rocprofiler-sdk needs libdw.so.1: apt-get install libdw1t64 failed'; exit 1; }
        fi
        /opt/rocm/bin/hipcc -O1 --offload-arch=gfx950 -o hip_trace /zlocm/tests/image/hip_trace.hip
        rocprofv3 --hip-trace --output-format csv -d /tmp/rocprof -o trace -- ./hip_trace
        cat /tmp/rocprof/trace_hip_api_trace.csv";
    let out = run("hip_trace", zlocm_run(&[("ZLOCM_LOG", "off")], &[], &["bash", "-c", code]));
    assert!(out.contains("hip_trace: ok"), "the program failed under rocprofv3");
    for (domain, api) in [
        ("HIP_COMPILER_API_EXT", "__hipRegisterFatBinary"),
        ("HIP_COMPILER_API_EXT", "__hipPushCallConfiguration"),
        ("HIP_RUNTIME_API_EXT", "hipMalloc"),
        ("HIP_RUNTIME_API_EXT", "hipMemcpy"),
        ("HIP_RUNTIME_API_EXT", "hipLaunchKernel"),
        ("HIP_RUNTIME_API_EXT", "hipDeviceSynchronize"),
        ("HIP_RUNTIME_API_EXT", "hipFree"),
    ] {
        let row = format!("\"{domain}\",\"{api}\",");
        assert!(out.contains(&row), "{api} is not in rocprofv3's HIP API trace (above)");
    }
}
