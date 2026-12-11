//! After ZLUDA's `cuda_macros`: the generated declarations (`zlocm-hip-sys/src/hip.rs`,
//! `zlocm-blas-sys/src/blas.rs`) are the single list of entry points. `hip_entry_points!` and
//! `blas_entry_points!` emit one `extern "C"` definition per function the real library exports (the export lists
//! beside the declarations): a call into the implementing module for the names listed (each argument converted by
//! `entry::FromC`, so a pointer may be taken as a reference), an unimplemented stub for the rest.
//! `hip_error_names!` emits the `hipError_t` name table.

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
    let (mut out, seen) = entry_points(HIP_RS, &exports(HIP_EXPORTS), &implemented, &unsupported, &quote!(crate::imp));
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
    let (mut out, seen) = entry_points(BLAS_RS, &exports, &implemented, &BTreeSet::new(), &quote!(crate::#library));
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

/// The definitions of the functions `rs` declares that `exports` lists, and their names.
fn entry_points(
    rs: &str,
    exports: &BTreeSet<&str>,
    implemented: &BTreeSet<String>,
    unsupported: &BTreeSet<String>,
    imp: &proc_macro2::TokenStream,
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
                quote!(crate::entry::call::<#ret>(#name, || unsafe {
                    #imp::#ident(#(crate::entry::FromC::from_c(#args)),*)
                }))
            } else if unsupported.contains(&name) {
                assert!(ret.to_string() == "hipError_t", "{name} is listed as unsupported but returns {ret}");
                quote!({ #(let _ = #args;)* crate::entry::call::<#ret>(#name, || hipErrorNotSupported) })
            } else {
                quote!({ #(let _ = #args;)* crate::entry::unimplemented::<#ret>(#name) })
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
