//! After ZLUDA's `cuda_macros`: the generated declarations (`zlocm-hip-sys/src/hip.rs`,
//! `zlocm-blas-sys/src/blas.rs`, `zlocm-dnn-sys/src/miopen.rs`) are the single list of entry points. `hip_entry_points!` and
//! `blas_entry_points!` emit one `extern "C"` definition per function the real library exports (the export lists
//! beside the declarations): a call into the implementing module for the names listed (each argument converted by
//! `entry::FromC`, so a pointer may be taken as a reference), an unimplemented stub for the rest.
//! `solver_entry_points!` does the same for libhipsolver (`zlocm-solver-sys/src/solver.rs`), where every export is
//! implemented; `math_entry_points!` for a math library given its declarations and export list (librocblas), where
//! every export is implemented as well; `sparse_entry_points!` for libhipsparse and libhipsparselt from the files it
//! names, calling a module of the implemented functions. `rocsparse_entry_points!` emits the rocSPARSE functions a module implements.
//! `library_entry_points!` does it for a math library whose implementing module, with its own `call`, it names
//! (libhipfft, librocrand...); `rocsolver_entry_points!` does for librocsolver what `math_entry_points!` does,
//! calling one generic function per LAPACK routine. `hip_error_names!` emits the `hipError_t` name table.

use proc_macro::TokenStream;
use quote::quote;
use std::collections::BTreeSet;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{FnArg, ForeignItem, Ident, Item, Pat, ReturnType, Token, bracketed};

const HIP_RS: &str = include_str!("../../zlocm-hip-sys/src/hip.rs");
const HIP_EXPORTS: &str = include_str!("../../zlocm-hip-sys/exports.txt");
const BLAS_RS: &str = include_str!("../../zlocm-blas-sys/src/blas.rs");
const HIPBLAS_EXPORTS: &str = include_str!("../../zlocm-blas-sys/exports-hipblas.txt");
const HIPBLASLT_EXPORTS: &str = include_str!("../../zlocm-blas-sys/exports-hipblaslt.txt");
const MIOPEN_RS: &str = include_str!("../../zlocm-dnn-sys/src/miopen.rs");
const MIOPEN_EXPORTS: &str = include_str!("../../zlocm-dnn/exports-MIOpen.txt");
const ROCSPARSE_RS: &str = include_str!("../../zlocm-rocsparse-sys/src/rocsparse.rs");
const ROCSPARSE_EXPORTS: &str = include_str!("../../zlocm-rocsparse/exports-rocsparse.txt");
const SOLVER_RS: &str = include_str!("../../zlocm-solver-sys/src/solver.rs");
const HIPSOLVER_EXPORTS: &str = include_str!("../../zlocm-solver/exports-hipsolver.txt");
const ROCSOLVER_RS: &str = include_str!("../../zlocm-rocsolver-sys/src/rocsolver.rs");
const ROCSOLVER_EXTRA_RS: &str = include_str!("../../zlocm-rocsolver-sys/src/extra.rs");
const ROCSOLVER_EXPORTS: &str = include_str!("../../zlocm-rocsolver/exports-rocsolver.txt");

struct Implemented(BTreeSet<String>);

impl Parse for Implemented {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let content;
        bracketed!(content in input);
        let names = Punctuated::<Ident, Token![,]>::parse_terminated(&content)?;
        Ok(Self(names.iter().map(Ident::to_string).collect()))
    }
}

/// `library, [implemented functions], [exported symbols written by hand]`
struct Lists(Ident, BTreeSet<String>, BTreeSet<String>);

impl Parse for Lists {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let library = input.parse::<Ident>()?;
        input.parse::<Token![,]>()?;
        let implemented = input.parse::<Implemented>()?.0;
        input.parse::<Token![,]>()?;
        let content;
        bracketed!(content in input);
        let names = Punctuated::<syn::LitStr, Token![,]>::parse_terminated(&content)?;
        Ok(Self(library, implemented, names.iter().map(syn::LitStr::value).collect()))
    }
}

fn exports(list: &'static str) -> BTreeSet<&'static str> {
    list.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_whitespace().next()).collect()
}

fn items(rs: &str) -> Vec<Item> {
    syn::parse_file(rs).expect("generated declarations parse").items
}

/// `[implemented functions], [functions the devices do not support]`
struct HipLists(BTreeSet<String>, BTreeSet<String>);

impl Parse for HipLists {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let implemented = input.parse::<Implemented>()?.0;
        input.parse::<Token![,]>()?;
        Ok(Self(implemented, input.parse::<Implemented>()?.0))
    }
}

/// `hip_entry_points!([hipGetDeviceCount, ...], [hipCreateTextureObject, ...])`: every function libamdhip64
/// exports that the HIP headers declare, calling `crate::imp` for those of the first list and returning
/// `hipErrorNotSupported` for those of the second (as AMD's runtime does on devices without the feature), and
/// `fn entry_point(name)` with their addresses.
#[proc_macro]
pub fn hip_entry_points(input: TokenStream) -> TokenStream {
    let HipLists(implemented, unsupported) = syn::parse_macro_input!(input as HipLists);
    let (mut out, seen) = entry_points(
        HIP_RS,
        &exports(HIP_EXPORTS),
        &implemented,
        &unsupported,
        &quote!(crate::imp),
        &quote!(crate::entry),
    );
    let arms = seen.iter().map(|name| {
        let ident = quote::format_ident!("{}", name);
        quote!(#name => Some(#ident as *const ::std::ffi::c_void))
    });
    out.extend(quote! {
        /// The address of the exported function `name` that this library defines from a declaration.
        pub fn entry_point(name: &str) -> Option<*const ::std::ffi::c_void> {
            match name { #(#arms,)* _ => None }
        }
    });
    out.into()
}

/// `blas_entry_points!(hipblas | hipblaslt, [hipblasCreate, ...], ["_ZN13hipblaslt_ext...", ...])`: for the
/// library named, its C functions as `hip_entry_points!` makes them, implemented in `crate::<library>`; every other
/// export not written by hand (the second list), such as hipblaslt_ext's C++ functions, becomes a stub that
/// reports itself unimplemented and returns `HIPBLAS_STATUS_NOT_SUPPORTED`.
#[proc_macro]
pub fn blas_entry_points(input: TokenStream) -> TokenStream {
    let Lists(library, implemented, by_hand) = syn::parse_macro_input!(input as Lists);
    let list = match library.to_string().as_str() {
        "hipblas" => HIPBLAS_EXPORTS,
        "hipblaslt" => HIPBLASLT_EXPORTS,
        l => panic!("no export list for {l}"),
    };
    let exports = exports(list);
    let (mut out, seen) = entry_points(
        BLAS_RS,
        &exports,
        &implemented,
        &BTreeSet::new(),
        &quote!(crate::#library),
        &quote!(crate::entry),
    );
    for name in &by_hand {
        assert!(exports.contains(name.as_str()), "{name} is written by hand but not exported by lib{library}");
    }
    for (k, name) in exports.iter().filter(|n| !seen.contains(**n) && !by_hand.contains(**n)).enumerate() {
        let ident = quote::format_ident!("zlocm_{library}_stub_{k}");
        out.extend(quote! {
            #[unsafe(export_name = #name)]
            pub extern "C" fn #ident() -> u32 { crate::entry::unimplemented::<u32>(#name) }
        });
    }
    out.into()
}

/// `module, "SYS_RS", "EXPORTS", [implemented functions], ["exports written by hand"]`
struct SparseLists(Ident, String, String, BTreeSet<String>, BTreeSet<String>);

impl Parse for SparseLists {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let module = input.parse::<Ident>()?;
        input.parse::<Token![,]>()?;
        let rs = input.parse::<syn::LitStr>()?.value();
        input.parse::<Token![,]>()?;
        let exports = input.parse::<syn::LitStr>()?.value();
        input.parse::<Token![,]>()?;
        let implemented = input.parse::<Implemented>()?.0;
        let mut by_hand = BTreeSet::new();
        if input.parse::<Option<Token![,]>>()?.is_some() && !input.is_empty() {
            let content;
            bracketed!(content in input);
            let names = Punctuated::<syn::LitStr, Token![,]>::parse_terminated(&content)?;
            by_hand = names.iter().map(syn::LitStr::value).collect();
            let _ = input.parse::<Option<Token![,]>>()?;
        }
        Ok(Self(module, rs, exports, implemented, by_hand))
    }
}

/// `sparse_entry_points!(module, "zlocm-x-sys/src/x.rs", "zlocm-x/exports-NAME.txt", [hipxCreate, ...], ["x_abort"])`:
/// the C functions of a math library's export list (paths under `crates/`) as `hip_entry_points!` makes them from the
/// declarations of the `.rs` file, implemented in `crate::module`, every other declared export a stub that reports
/// itself unimplemented (`crate::entry::unimplemented`, by its return type). Exports without a declaration must be
/// in the optional last list, written by the crate itself.
#[proc_macro]
pub fn sparse_entry_points(input: TokenStream) -> TokenStream {
    let SparseLists(module, rs, list, implemented, by_hand) = syn::parse_macro_input!(input as SparseLists);
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let read = |p: &str| {
        let path = crates.join(p).canonicalize().unwrap_or_else(|e| panic!("{p}: {e}"));
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        (path.display().to_string(), text)
    };
    let ((rs_path, rs_text), (list_path, list_text)) = (read(&rs), read(&list));
    let list_text: &'static str = Box::leak(list_text.into_boxed_str());
    let exports = exports(list_text);
    let (mut out, seen) = entry_points(
        &rs_text,
        &exports,
        &implemented,
        &BTreeSet::new(),
        &quote!(crate::#module),
        &quote!(crate::entry),
    );
    if let Some(name) = exports.iter().find(|n| !seen.contains(**n) && !by_hand.contains(**n)) {
        panic!("{name} is exported but neither declared in {rs} nor written by hand");
    }
    for name in &by_hand {
        assert!(exports.contains(name.as_str()), "{name} is written by hand but not exported");
    }
    // Rebuilds the crate when either file changes.
    out.extend(quote! {
        const _: &str = include_str!(#rs_path);
        const _: &str = include_str!(#list_path);
    });
    out.into()
}

/// `dnn_entry_points!([miopenCreate, ...], [miopenGetTensorCastType, ...])`: libMIOpen's C functions as
/// `hip_entry_points!` makes them, implemented in `crate::miopen`; the exports the header does not declare are written
/// by hand (the second list). An export in neither becomes a stub that reports itself unimplemented and returns
/// `miopenStatusNotImplemented`.
#[proc_macro]
pub fn dnn_entry_points(input: TokenStream) -> TokenStream {
    let HipLists(implemented, by_hand) = syn::parse_macro_input!(input as HipLists);
    let exports = exports(MIOPEN_EXPORTS);
    let (mut out, seen) = entry_points(
        MIOPEN_RS,
        &exports,
        &implemented,
        &BTreeSet::new(),
        &quote!(crate::miopen),
        &quote!(crate::entry),
    );
    for (k, name) in exports.iter().filter(|n| !seen.contains(**n) && !by_hand.contains(**n)).enumerate() {
        let ident = quote::format_ident!("zlocm_miopen_stub_{k}");
        out.extend(quote! {
            #[unsafe(export_name = #name)]
            pub extern "C" fn #ident() -> u32 { crate::entry::unimplemented::<u32>(#name) }
        });
    }
    out.into()
}

/// `solver_entry_points!()`: every C function libhipsolver exports, as `hip_entry_points!` makes them, each
/// implemented in `crate::imp` (a function missing there fails the build).
#[proc_macro]
pub fn solver_entry_points(_: TokenStream) -> TokenStream {
    let exports = exports(HIPSOLVER_EXPORTS);
    let all = exports.iter().map(|n| n.to_string()).collect();
    let (out, seen) =
        entry_points(SOLVER_RS, &exports, &all, &BTreeSet::new(), &quote!(crate::imp), &quote!(crate::entry));
    for name in &exports {
        assert!(seen.contains(*name), "{name} is exported by libhipsolver but not declared");
    }
    out.into()
}

/// `module, "DECLARATIONS", "EXPORTS", [implemented functions]`
struct LibraryLists(Ident, syn::LitStr, syn::LitStr, BTreeSet<String>);

impl Parse for LibraryLists {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let module = input.parse::<Ident>()?;
        input.parse::<Token![,]>()?;
        let rs = input.parse::<syn::LitStr>()?;
        input.parse::<Token![,]>()?;
        let list = input.parse::<syn::LitStr>()?;
        input.parse::<Token![,]>()?;
        Ok(Self(module, rs, list, input.parse::<Implemented>()?.0))
    }
}

/// `library_entry_points!(hipfft, "../zlocm-fft-sys/src/fft.rs", "exports-hipfft.txt", [hipfftCreate, ...])`: the
/// functions a math library exports (the list, one name a line, `#` comments), each defined with its signature from
/// the generated declarations (both paths relative to the calling crate's directory). Those of the list call
/// `crate::<module>::<name>` through `crate::<module>::call`, which also provides `FromC`; any other calls
/// `crate::<module>::unimplemented`. An export without a declaration fails the build.
#[proc_macro]
pub fn library_entry_points(input: TokenStream) -> TokenStream {
    let LibraryLists(module, rs, list, implemented) = syn::parse_macro_input!(input as LibraryLists);
    let dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("built by cargo"));
    let read = |p: &syn::LitStr| {
        let path = dir.join(p.value());
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        (path.display().to_string(), text)
    };
    let ((rs_path, rs_text), (list_path, list_text)) = (read(&rs), read(&list));
    let exports: BTreeSet<&str> =
        list_text.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_whitespace().next()).collect();
    let imp = quote!(crate::#module);
    let (mut out, seen) = entry_points(&rs_text, &exports, &implemented, &BTreeSet::new(), &imp, &imp);
    for name in &exports {
        assert!(seen.contains(*name), "{name} is exported but not declared in {rs_path}");
    }
    // Rebuilds when either file changes.
    out.extend(quote! {
        const _: &[u8] = include_bytes!(#rs_path);
        const _: &[u8] = include_bytes!(#list_path);
    });
    out.into()
}

/// The definitions of the functions `rs` declares that `exports` lists, and their names.
fn entry_points(
    rs: &str,
    exports: &BTreeSet<&str>,
    implemented: &BTreeSet<String>,
    unsupported: &BTreeSet<String>,
    imp: &proc_macro2::TokenStream,
    entry: &proc_macro2::TokenStream,
) -> (proc_macro2::TokenStream, BTreeSet<String>) {
    let mut out = proc_macro2::TokenStream::new();
    let mut seen = BTreeSet::new();
    for item in items(rs) {
        let Item::ForeignMod(block) = item else { continue };
        for f in block.items {
            let ForeignItem::Fn(f) = f else { continue };
            let name = f.sig.ident.to_string();
            if !exports.contains(name.as_str()) || !seen.insert(name.clone()) {
                continue;
            }
            let ident = &f.sig.ident;
            let inputs = &f.sig.inputs;
            let output = &f.sig.output;
            let ret = match output {
                ReturnType::Default => quote!(()),
                ReturnType::Type(_, t) => quote!(#t),
            };
            let args: Vec<_> = inputs
                .iter()
                .filter_map(|a| match a {
                    FnArg::Typed(p) => match &*p.pat {
                        Pat::Ident(i) => Some(i.ident.clone()),
                        _ => None,
                    },
                    FnArg::Receiver(_) => None,
                })
                .collect();
            let body = if implemented.contains(&name) {
                // Each argument as the implementation takes it (`entry::FromC`).
                quote!(#entry::call::<#ret>(#name, || unsafe {
                    #imp::#ident(#(#entry::FromC::from_c(#args)),*)
                }))
            } else if unsupported.contains(&name) {
                assert!(ret.to_string() == "hipError_t", "{name} is listed as unsupported but returns {ret}");
                quote!({ #(let _ = #args;)* #entry::call::<#ret>(#name, || hipErrorNotSupported) })
            } else {
                quote!({ #(let _ = #args;)* #entry::unimplemented::<#ret>(#name) })
            };
            out.extend(quote! {
                #[unsafe(no_mangle)]
                #[allow(clippy::too_many_arguments, clippy::missing_safety_doc)]
                pub unsafe extern "C" fn #ident(#inputs) #output { #body }
            });
        }
    }
    for name in implemented {
        assert!(seen.contains(name), "{name} is listed as implemented but is not an exported declaration");
        assert!(!unsupported.contains(name), "{name} is listed as implemented and as unsupported");
    }
    for name in unsupported {
        assert!(seen.contains(name), "{name} is listed as unsupported but is not an exported declaration");
    }
    (out, seen)
}

/// `rocsolver_entry_points!([getrf, ...])`: every function librocsolver exports, declared by rocSOLVER's headers
/// (`zlocm-rocsolver-sys`) or by its source (`extra.rs` there). A typed function `rocsolver_<p><routine>[_batched |
/// _strided_batched][_64]` (`p` the precision: s, d, c or z) calls `crate::imp::<routine>::<T>` with `T` the
/// precision's type, a `crate::Ctx` naming the function, its arguments converted by `crate::arg::Arg` (a pointer to
/// a `crate::Buf`, a rocBLAS integer to `i64`), each `stride*` argument folded into the pointer before it
/// (`crate::arg::Strided`), and `1` for `batch_count` where the function has none. Every other function
/// (`rocsolver_create_handle`, `rocsolver_log_begin`, ...) calls `crate::imp::<name>` with its arguments converted
/// by `entry::FromC`. Routines of the list return `rocblas_status_not_implemented` instead.
#[proc_macro]
pub fn rocsolver_entry_points(input: TokenStream) -> TokenStream {
    let unimplemented = syn::parse_macro_input!(input as Implemented).0;
    let exports = exports(ROCSOLVER_EXPORTS);
    let mut out = proc_macro2::TokenStream::new();
    let mut seen = BTreeSet::new();
    let mut used = BTreeSet::new();
    for item in items(ROCSOLVER_RS).into_iter().chain(items(ROCSOLVER_EXTRA_RS)) {
        let Item::ForeignMod(block) = item else { continue };
        for f in block.items {
            let ForeignItem::Fn(f) = f else { continue };
            let name = f.sig.ident.to_string();
            if !exports.contains(name.as_str()) || !seen.insert(name.clone()) {
                continue;
            }
            let ident = &f.sig.ident;
            let inputs = &f.sig.inputs;
            let output = &f.sig.output;
            let params: Vec<(Ident, syn::Type)> = inputs
                .iter()
                .filter_map(|a| match a {
                    FnArg::Typed(p) => match &*p.pat {
                        Pat::Ident(i) => Some((i.ident.clone(), (*p.ty).clone())),
                        _ => None,
                    },
                    FnArg::Receiver(_) => None,
                })
                .collect();
            let names: Vec<_> = params.iter().map(|(n, _)| n.clone()).collect();
            let body = match typed(&name) {
                None => quote!(crate::entry::call(#name, || unsafe {
                    crate::imp::#ident(#(crate::entry::FromC::from_c(#names)),*)
                })),
                Some((precision, routine, form)) => {
                    let routine_ident = quote::format_ident!("{}", routine);
                    used.insert(routine.clone());
                    if unimplemented.contains(&routine) {
                        quote!({ #(let _ = #names;)* crate::entry::unimplemented(#name) })
                    } else {
                        let t = match precision {
                            's' => quote!(f32),
                            'd' => quote!(f64),
                            'c' => quote!(rocblas_float_complex),
                            _ => quote!(rocblas_double_complex),
                        };
                        let mut args = Vec::new();
                        for (i, (n, _)) in params.iter().enumerate() {
                            let s = n.to_string();
                            if s.starts_with("stride") {
                                continue;
                            }
                            let next_is_stride = params[i + 1..]
                                .iter()
                                .take_while(|(_, t)| !matches!(t, syn::Type::Ptr(_)))
                                .find(|(m, _)| m.to_string().starts_with("stride"));
                            match (&params[i].1, next_is_stride) {
                                (syn::Type::Ptr(_), Some((stride, _))) => {
                                    args.push(quote!(crate::arg::Strided::strided(#n, #stride)))
                                }
                                _ => args.push(quote!(crate::arg::Arg::arg(#n))),
                            }
                        }
                        if !names.iter().any(|n| n == "batch_count") {
                            args.push(quote!(1i64));
                        }
                        quote!(crate::entry::call(#name, || unsafe {
                            crate::imp::#routine_ident::<#t>(&crate::Ctx::new(#name, #form), #(#args),*)
                        }))
                    }
                }
            };
            out.extend(quote! {
                #[unsafe(no_mangle)]
                #[allow(clippy::too_many_arguments, clippy::missing_safety_doc, non_snake_case, unused_unsafe)]
                pub unsafe extern "C" fn #ident(#inputs) #output { #body }
            });
        }
    }
    for name in &exports {
        assert!(seen.contains(*name), "librocsolver exports {name}, which nothing declares");
    }
    for routine in &unimplemented {
        assert!(used.contains(routine), "{routine} is listed as unimplemented but is no exported routine");
    }
    let names: Vec<_> = seen.iter().collect();
    let idents: Vec<_> = seen.iter().map(|n| quote::format_ident!("{}", n)).collect();
    out.extend(quote! {
        /// The address of the exported function `name` (for callers that pick one by name, as the tests do).
        pub fn entry_point(name: &str) -> Option<*const ()> {
            match name {
                #(#names => Some(#idents as *const ()),)*
                _ => None,
            }
        }
    });
    out.into()
}

/// The precision, routine and form (0 plain, 1 batched, 2 strided batched) of a typed rocSOLVER function name.
fn typed(name: &str) -> Option<(char, String, u8)> {
    let rest = name.strip_prefix("rocsolver_")?;
    if ["set_", "get_", "create_", "destroy_", "log_"].iter().any(|p| rest.starts_with(p)) {
        return None;
    }
    let precision = rest.chars().next()?;
    let mut routine = &rest[1..];
    routine = routine.strip_suffix("_64").unwrap_or(routine);
    let form = if let Some(r) = routine.strip_suffix("_strided_batched") {
        routine = r;
        2
    } else if let Some(r) = routine.strip_suffix("_batched") {
        routine = r;
        1
    } else {
        0
    };
    Some((precision, routine.to_string(), form))
}

/// `hip_error_names!()`: `fn error_name(e: hipError_t) -> Option<&'static CStr>` over every `hipError_t` const.
#[proc_macro]
pub fn hip_error_names(_: TokenStream) -> TokenStream {
    let mut arms = Vec::new();
    let mut values = BTreeSet::new();
    for item in items(HIP_RS) {
        let Item::Const(c) = item else { continue };
        let is_error = matches!(&*c.ty, syn::Type::Path(p) if p.path.is_ident("hipError_t"));
        let syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Int(v), .. }) = &*c.expr else { continue };
        // Aliases (several names for one value) keep the first name.
        if is_error && values.insert(v.base10_digits().to_string()) {
            let ident = &c.ident;
            let name = syn::LitCStr::new(&std::ffi::CString::new(ident.to_string()).unwrap(), ident.span());
            arms.push(quote!(#ident => Some(#name)));
        }
    }
    quote! {
        pub fn error_name(e: hipError_t) -> Option<&'static ::std::ffi::CStr> {
            #[allow(unreachable_patterns)]
            match e { #(#arms,)* _ => None }
        }
    }
    .into()
}

/// `"declarations", "exports", ["undeclared or variadic export written by hand", ...]`
struct MathLists(String, String, BTreeSet<String>);

impl Parse for MathLists {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let rs = input.parse::<syn::LitStr>()?.value();
        input.parse::<Token![,]>()?;
        let list = input.parse::<syn::LitStr>()?.value();
        input.parse::<Token![,]>()?;
        let content;
        bracketed!(content in input);
        let names = Punctuated::<syn::LitStr, Token![,]>::parse_terminated(&content)?;
        Ok(Self(rs, list, names.iter().map(syn::LitStr::value).collect()))
    }
}

/// `math_entry_points!("zlocm-x-sys/src/x.rs", "zlocm-x/exports-x.txt", ["x_undeclared", ...])`, paths relative to
/// `crates/`: a math library's entry points. Every function the declarations declare and the export list lists
/// becomes an `extern "C"` definition with the declared signature calling `crate::imp::<name>` through
/// `crate::entry::call`, which also gets the arguments' names and values for logging (`crate::entry::Value`);
/// the exports named in the list (undeclared ones and variadic ones) are written by hand. Every export is defined.
#[proc_macro]
pub fn math_entry_points(input: TokenStream) -> TokenStream {
    let MathLists(rs_path, list_path, by_hand) = syn::parse_macro_input!(input as MathLists);
    let crates = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let read = |p: &str| {
        let path = format!("{crates}/{p}");
        (std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}")), path)
    };
    let (rs, rs_file) = read(&rs_path);
    let (list, list_file) = read(&list_path);
    let exports: BTreeSet<&str> =
        list.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_whitespace().next()).collect();
    // Rebuilt when either file changes.
    let mut out = quote! {
        const _: &str = include_str!(#rs_file);
        const _: &str = include_str!(#list_file);
    };
    let mut seen = BTreeSet::new();
    for item in items(&rs) {
        let Item::ForeignMod(block) = item else { continue };
        for f in block.items {
            let ForeignItem::Fn(f) = f else { continue };
            let name = f.sig.ident.to_string();
            if !exports.contains(name.as_str()) || by_hand.contains(&name) || !seen.insert(name.clone()) {
                continue;
            }
            assert!(f.sig.variadic.is_none(), "{name} is variadic: write it by hand");
            let ident = &f.sig.ident;
            let inputs = &f.sig.inputs;
            let output = &f.sig.output;
            let ret = match output {
                ReturnType::Default => quote!(()),
                ReturnType::Type(_, t) => quote!(#t),
            };
            let args: Vec<_> = inputs
                .iter()
                .filter_map(|a| match a {
                    FnArg::Typed(p) => match &*p.pat {
                        Pat::Ident(i) => Some(i.ident.clone()),
                        _ => None,
                    },
                    FnArg::Receiver(_) => None,
                })
                .collect();
            let arg_names: Vec<_> = args.iter().map(Ident::to_string).collect();
            out.extend(quote! {
                #[unsafe(no_mangle)]
                #[allow(clippy::too_many_arguments, clippy::missing_safety_doc)]
                pub unsafe extern "C" fn #ident(#inputs) #output {
                    crate::entry::call::<#ret>(
                        #name,
                        || vec![#((#arg_names, crate::entry::Value::from(#args))),*],
                        || unsafe { crate::imp::#ident(#(crate::entry::FromC::from_c(#args)),*) },
                    )
                }
            });
        }
    }
    for name in &exports {
        assert!(
            seen.contains(*name) || by_hand.contains(*name),
            "{name} is exported but neither declared nor written by hand"
        );
    }
    for name in &by_hand {
        assert!(exports.contains(name.as_str()), "{name} is written by hand but not exported");
    }
    out.into()
}

/// `implementation => [exported, ...]`, comma-separated.
struct Implementations(Vec<(Ident, Vec<Ident>)>);

impl Parse for Implementations {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut out = Vec::new();
        while !input.is_empty() {
            let imp = input.parse::<Ident>()?;
            input.parse::<Token![=>]>()?;
            let content;
            bracketed!(content in input);
            let names = Punctuated::<Ident, Token![,]>::parse_terminated(&content)?;
            out.push((imp, names.into_iter().collect()));
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }
        Ok(Self(out))
    }
}

/// `rocsparse_entry_points!(csrmv => [rocsparse_scsrmv, rocsparse_dcsrmv], create_handle => [rocsparse_create_handle])`:
/// in the invoking module (which has `zlocm_rocsparse_sys::*` in scope), each exported function listed with the
/// signature rocSPARSE's header declares, calling the module's function named before it with every argument
/// converted by `entry::FromC`. One implementation serves several exports when it is generic over the types that
/// tell them apart (`csrmv::<T>` for `rocsparse_[sdcz]csrmv`).
#[proc_macro]
pub fn rocsparse_entry_points(input: TokenStream) -> TokenStream {
    let Implementations(list) = syn::parse_macro_input!(input as Implementations);
    let exports = exports(ROCSPARSE_EXPORTS);
    let mut by_name = std::collections::BTreeMap::new();
    for (imp, names) in &list {
        for name in names {
            let name = name.to_string();
            assert!(exports.contains(name.as_str()), "{name} is not exported by librocsparse");
            assert!(by_name.insert(name.clone(), imp.clone()).is_none(), "{name} is listed twice");
        }
    }
    let mut out = proc_macro2::TokenStream::new();
    for item in items(ROCSPARSE_RS) {
        let Item::ForeignMod(block) = item else { continue };
        for f in block.items {
            let ForeignItem::Fn(f) = f else { continue };
            let Some(imp) = by_name.remove(&f.sig.ident.to_string()) else { continue };
            let name = f.sig.ident.to_string();
            let (ident, inputs, output) = (&f.sig.ident, &f.sig.inputs, &f.sig.output);
            let ret = match output {
                ReturnType::Default => quote!(()),
                ReturnType::Type(_, t) => quote!(#t),
            };
            let args = inputs.iter().filter_map(|a| match a {
                FnArg::Typed(p) => match &*p.pat {
                    Pat::Ident(i) => Some(i.ident.clone()),
                    _ => None,
                },
                FnArg::Receiver(_) => None,
            });
            out.extend(quote! {
                #[unsafe(no_mangle)]
                #[allow(clippy::too_many_arguments, clippy::missing_safety_doc)]
                pub unsafe extern "C" fn #ident(#inputs) #output {
                    crate::entry::call::<#ret>(#name, || unsafe {
                        crate::entry::Out::out(#imp(#(crate::entry::FromC::from_c(#args)),*))
                    })
                }
            });
        }
    }
    if let Some(name) = by_name.keys().next() {
        panic!("{name} is listed but rocSPARSE's header does not declare it");
    }
    out.into()
}
