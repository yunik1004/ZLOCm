// What a test needs and this machine lacks (a GPU, an NVIDIA library, a file) fails the test, saying what is missing
// and how to provide it. Loaded with `#[path = "common/require.rs"] mod require;` by a test, and with
// `mod require { include!("require.rs"); }` by the helpers of common/ (a file may be loaded as a module only once).

/// Fails the calling test: it needs `what`, which is missing; `how` says how to provide it.
#[allow(dead_code)]
#[track_caller]
pub fn missing(what: &str, how: &str) -> ! {
    panic!("missing {what}: this test needs it ({how})")
}

/// How to provide a GPU.
#[allow(dead_code)]
pub const GPU: &str = "an NVIDIA GPU and its driver, libcuda.so.1";

/// How to provide an NVIDIA library of the CUDA toolkit.
#[allow(dead_code)]
pub const TOOLKIT: &str = "the CUDA toolkit's /usr/local/cuda/lib64, or a directory of ZLOCM_NVIDIA_LIBS";

/// How to provide cuDNN or cuSPARSELt, which the CUDA toolkit does not have.
#[allow(dead_code)]
pub const NVIDIA_LIBS: &str = "set ZLOCM_NVIDIA_LIBS to the colon-separated directories of cuDNN and cuSPARSELt";
