//! Writes `OUT_DIR/rocsparse.rs`: for every function of rocSPARSE's declarations (zlocm-rocsparse-sys's
//! `rocsparse.rs`, and the CSR constructor hipSPARSE calls that the header leaves out) a Rust function of the same
//! name and signature that calls rocSPARSE's, resolved from the process at first use (`src/rocsparse.rs`), as AMD's
//! libhipsparse calls the librocsparse.so.1 it needs. Also `keep_rocsparse.rs`, which references every export of
//! zlocm-rocsparse, for the tests: they run on zlocm's rocSPARSE linked into the test binary, which exports its
//! symbols (-rdynamic) for the resolution to find (included by tests/integration/common/sparse_links.rs).

use quote::quote;
use std::fmt::Write;

/// A rocSPARSE function hipSPARSE calls that rocsparse.h does not declare (rocsparse_auxiliary.cpp).
const EXTRA: &str = r#"unsafe extern "C" {
    pub fn rocsparse_create_csr_descr_SWDEV_453599(
        descr: *mut rocsparse_spmat_descr,
        rows: i64,
        cols: i64,
        nnz: i64,
        csr_row_ptr: *mut ::std::os::raw::c_void,
        csr_col_ind: *mut ::std::os::raw::c_void,
        csr_val: *mut ::std::os::raw::c_void,
        row_ptr_type: rocsparse_indextype,
        col_ind_type: rocsparse_indextype,
        idx_base: rocsparse_index_base,
        data_type: rocsparse_datatype,
    ) -> rocsparse_status;
}"#;

fn main() {
    println!("cargo:rustc-link-arg-tests=-rdynamic");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let decls = "../zlocm-rocsparse-sys/src/rocsparse.rs";
    let list = "../zlocm-rocsparse/exports-rocsparse.txt";
    println!("cargo:rerun-if-changed={decls}");
    println!("cargo:rerun-if-changed={list}");
    let text = std::fs::read_to_string(decls).expect("zlocm-rocsparse-sys's rocsparse.rs");
    let mut fns = Vec::new();
    for src in [syn::parse_file(&text).expect("rocsparse.rs parses"), syn::parse_str(EXTRA).unwrap()] {
        for item in src.items {
            let syn::Item::ForeignMod(m) = item else { continue };
            for item in m.items {
                let syn::ForeignItem::Fn(f) = item else { continue };
                let sig = f.sig;
                let name = &sig.ident;
                let cname = syn::LitCStr::new(
                    &std::ffi::CString::new(name.to_string()).unwrap(),
                    proc_macro2::Span::call_site(),
                );
                let (args, tys): (Vec<_>, Vec<_>) = sig
                    .inputs
                    .iter()
                    .map(|a| match a {
                        syn::FnArg::Typed(p) => (p.pat.clone(), p.ty.clone()),
                        syn::FnArg::Receiver(_) => unreachable!(),
                    })
                    .unzip();
                let ret = &sig.output;
                let doc = format!("rocSPARSE's `{name}`, resolved at first use.");
                fns.push(quote! {
                    #[doc = #doc]
                    #[inline]
                    pub unsafe fn #name(#(#args: #tys),*) #ret {
                        static F: AtomicUsize = AtomicUsize::new(0);
                        let f = function(&F, #cname);
                        // SAFETY: rocSPARSE's declaration of the function at `f`; the caller's arguments.
                        unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(#(#tys),*) #ret>(f)(#(#args),*) }
                    }
                });
            }
        }
    }
    std::fs::write(out.join("rocsparse.rs"), quote!(#(#fns)*).to_string()).unwrap();

    let names: Vec<String> = std::fs::read_to_string(list)
        .expect("zlocm-rocsparse's export list")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.split_whitespace().next().unwrap().to_string())
        .collect();
    let mut keep = String::from("unsafe extern \"C\" {\n");
    for n in &names {
        writeln!(keep, "    #[allow(clashing_extern_declarations)]\n    safe fn {n}();").unwrap();
    }
    writeln!(keep, "}}\n\n/// Every rocSPARSE export, referenced.\n#[used]\npub static KEEP_ROCSPARSE: KeepRocsparse<{}> = KeepRocsparse([", names.len()).unwrap();
    for n in &names {
        writeln!(keep, "    {n} as *const (),").unwrap();
    }
    keep.push_str("]);\n");
    std::fs::write(out.join("keep_rocsparse.rs"), keep).unwrap();
}
