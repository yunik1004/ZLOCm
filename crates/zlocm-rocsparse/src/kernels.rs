//! zlocm-rocsparse's CUDA kernels: one fat binary per file of `cu/`, compiled by `build.rs`.

use zlocm_kernels::Kernels;

/// Embeds `cu/NAME.cu`'s fat binary as `pub static NAME`.
macro_rules! fatbins {
    ($($name:ident),* $(,)?) => {
        $(
            #[allow(non_upper_case_globals)]
            pub static $name: Kernels =
                Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/", stringify!($name), ".fatbin")));
        )*

        /// Loads every module into the current context with all its functions (`rocsparse_create_handle`), as HIP
        /// loads rocSPARSE's code object whole: no later call loads one while its stream is being captured, nor
        /// fails a launch (which rocSPARSE does not report) for want of memory to load its kernel. Kernels that fail
        /// to load here are loaded when launched.
        pub fn ready() {
            $(
                let _ = $name.ready_all();
            )*
        }
    };
}

fatbins!(
    conversion, extra, generic, gtsv, hyb, level1, level2, level3, prec, sconv, sddmm, spmm, spmv, spmvf, trsv, util
);
