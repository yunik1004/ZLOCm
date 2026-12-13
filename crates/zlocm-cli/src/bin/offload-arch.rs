//! zlocm's offload-arch (and amdgpu-arch, a link to it): one line per GPU with the kernel architecture (ZLOCM_ARCH,
//! gfx950 when unset, when devices report the real GPU's name and limits but run gfx950 code), as LLVM's prints the
//! AMD GPUs it finds. LLVM's reads the KFD topology in sysfs, which zlocm does not have, and then prints nothing.
//! zlocm-run mounts it over the image's. Built for x86_64-unknown-linux-musl, statically, so that it runs whatever the
//! image's C library.

fn main() {
    let arch = match std::env::var("ZLOCM_ARCH").as_deref() {
        Ok("gfx1250") => "gfx1250",
        _ => "gfx950",
    };
    let gpus = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=index", "--format=csv,noheader"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).split_whitespace().count())
        .unwrap_or(0);
    for _ in 0..gpus {
        println!("{arch}");
    }
}
