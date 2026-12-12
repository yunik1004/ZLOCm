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

        /// Loads every module into the current context (`rocsparse_create_handle`), so that no later call loads one
        /// while its stream is being captured. Kernels that fail to load fail when launched.
        pub fn ready() {
            $(
                let _ = $name.ready("zlocm_ready");
            )*
        }
    };
}

fatbins!(conversion, extra, generic, hyb, level1, level2, level3, prec, util);
