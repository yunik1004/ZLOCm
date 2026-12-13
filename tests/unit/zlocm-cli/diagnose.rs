use super::*;

#[test]
fn reports_mounted_and_original_libraries() {
    let maps = "\
1-2 r-xp 0000 08:01 1     /opt/rocm/lib/libamdhip64.so.7.2.4\n\
2-3 r--p 1000 08:01 1     /opt/rocm/lib/libamdhip64.so.7.2.4\n\
3-4 r-xp 0000 08:01 1     /opt/python env/lib/librocblas.so.5\n\
4-5 r-xp 0000 08:01 2     /usr/local/cuda/lib64/libcublas.so.13\n\
5-6 r--p 0000 08:01 1     /other/file\n";
    let mountinfo = "42 41 08:01 /home/me/build\\040directory/zlocm/libamdhip64.so.7 \
                     /opt/rocm/lib/libamdhip64.so.7.2.4 ro - ext4 /dev/nvme0 ro\n";
    let libraries = loaded(maps, mountinfo);
    assert_eq!(libraries.len(), 3);
    let source = |name| libraries.iter().find(|lib| lib.0 == name).unwrap().2.as_str();
    assert_eq!(source("libamdhip64.so.7"), "ZLOCm replacement (/home/me/build directory/zlocm/libamdhip64.so.7)");
    assert_eq!(source("librocblas.so.5"), "ROCm library");
    assert_eq!(source("libcublas.so.13"), "NVIDIA library");
}
