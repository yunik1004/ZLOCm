//! After ZLUDA's `cuda_macros`: the generated declarations (`zlocm-hip-sys/src/hip.rs`,
//! `zlocm-blas-sys/src/blas.rs`, `zlocm-dnn-sys/src/miopen.rs`) are the single list of entry points. `hip_entry_points!` and
//! `blas_entry_points!` emit one `extern "C"` definition per function the real library exports (the export lists
//! beside the declarations): a call into the implementing module for the names listed (each argument converted by
//! `entry::FromC`, so a pointer may be taken as a reference), an unimplemented stub for the rest.
//! `solver_entry_points!` does the same for libhipsolver (`zlocm-solver-sys/src/solver.rs`), where every export is
//! implemented, a typed one by a generic function of its routine; `math_entry_points!` for a math library given its declarations and export list (librocblas), where
//! every export is implemented as well; `sparse_entry_points!` for libhipsparse and libhipsparselt from the files it
//! names, calling a module of the implemented functions. `rocsparse_entry_points!` emits the rocSPARSE functions a module implements.
//! `library_entry_points!` does it for a math library whose implementing module, with its own `call`, it names
//! (libhipfft, librocrand...); `rocsolver_entry_points!` does for librocsolver what `math_entry_points!` does,
//! calling one generic function per LAPACK routine. `hip_error_names!` emits the `hipError_t` name table.

use proc_macro::TokenStream;
use quote::{ToTokens, quote};
use std::collections::BTreeSet;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{FnArg, ForeignItem, Ident, Item, Pat, ReturnType, Token, bracketed};

const HIP_RS: &str = include_str!("../../zlocm-hip-sys/src/hip.rs");
const HIP_EXPORTS: &str = include_str!("../../zlocm-hip-sys/exports.txt");
const HIP_TABLES: &str = include_str!("../../zlocm-hip-sys/api-tables.txt");
const BLAS_RS: &str = include_str!("../../zlocm-blas-sys/src/blas.rs");
const HIPBLAS_EXPORTS: &str = include_str!("../../zlocm-blas-sys/exports-hipblas.txt");
const HIPBLASLT_EXPORTS: &str = include_str!("../../zlocm-blas-sys/exports-hipblaslt.txt");
const MIOPEN_RS: &str = include_str!("../../zlocm-dnn-sys/src/miopen.rs");
const MIOPEN_EXPORTS: &str = include_str!("../../zlocm-dnn/exports-MIOpen.txt");
const MIOPEN_LOG: &str = include_str!("../../zlocm-dnn/log-functions.txt");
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
/// `fn entry_point(name)` with their addresses. As in AMD's runtime (hipamd/src/hip_table_interface.cpp), an export
/// that HIP's dispatch tables hold (`zlocm-hip-sys/api-tables.txt`) calls through its entry (`crate::dispatch::load`),
/// which starts at the function's body, `table_<name>`; the three tables (`HipDispatchTable`,
/// `HipCompilerDispatchTable`, `HipToolsDispatchTable` and their statics `HIP_DISPATCH_TABLE`, ...) are emitted
/// here with the same layout as hip_api_trace.hpp's. An entry whose function libamdhip64 exports without a
/// declaration starts at `crate::extra::table_<name>` (`#[dispatched]`); one zlocm does not export is null.
#[proc_macro]
pub fn hip_entry_points(input: TokenStream) -> TokenStream {
    let HipLists(implemented, unsupported) = syn::parse_macro_input!(input as HipLists);
    let traced = traced_arguments(HIP_RS);
    let tables = hip_tables();
    let exports = exports(HIP_EXPORTS);
    let (mut out, seen) = entry_points_traced(
        HIP_RS,
        &exports,
        &implemented,
        &unsupported,
        &quote!(crate::imp),
        &quote!(crate::entry),
        false,
        Some(&traced),
        Some(&tables),
        &|_| Default::default(),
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
    out.extend(dispatch_tables(&tables, &seen, &exports));
    out.into()
}

/// A field of one of HIP's dispatch tables (`zlocm-hip-sys/api-tables.txt`).
struct TableField {
    /// The table's type, `HipDispatchTable`.
    table: String,
    /// `hipMalloc_fn`.
    field: String,
    /// The function the field holds, `hipMalloc`.
    function: String,
}

/// The fields of HIP's dispatch tables, in their order, and the versions of `define` lines.
struct HipTables {
    fields: Vec<TableField>,
    defines: std::collections::BTreeMap<String, String>,
}

impl HipTables {
    fn field(&self, function: &str) -> Option<&TableField> {
        self.fields.iter().find(|f| f.function == function)
    }
}

fn hip_tables() -> HipTables {
    let mut fields = Vec::new();
    let mut defines = std::collections::BTreeMap::new();
    for line in HIP_TABLES.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        match line.split_whitespace().collect::<Vec<_>>().as_slice() {
            ["define", name, value] => {
                defines.insert(name.to_string(), value.to_string());
            }
            [table, field, function, _step] => fields.push(TableField {
                table: table.to_string(),
                field: field.to_string(),
                function: function.to_string(),
            }),
            _ => panic!("api-tables.txt: unexpected line `{line}`"),
        }
    }
    HipTables { fields, defines }
}

/// The static holding a table: `HipCompilerDispatchTable` is `HIP_COMPILER_DISPATCH_TABLE`.
fn table_static(table: &str) -> Ident {
    let mut name = String::new();
    for (i, c) in table.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            name.push('_');
        }
        name.push(c.to_ascii_uppercase());
    }
    quote::format_ident!("{}", name)
}

/// The export of `function` that calls through its table entry, the function's body being `table_<function>`.
fn dispatched_export(
    field: &TableField,
    export: proc_macro2::TokenStream,
    ident: &Ident,
    inputs: &Punctuated<FnArg, Token![,]>,
    output: &ReturnType,
) -> proc_macro2::TokenStream {
    let table = table_static(&field.table);
    let entry = quote::format_ident!("{}", field.field);
    let types = inputs.iter().filter_map(|a| match a {
        FnArg::Typed(p) => Some(&p.ty),
        FnArg::Receiver(_) => None,
    });
    let args = inputs.iter().filter_map(|a| match a {
        FnArg::Typed(p) => match &*p.pat {
            Pat::Ident(i) => Some(&i.ident),
            _ => None,
        },
        FnArg::Receiver(_) => None,
    });
    quote! {
        #export
        #[allow(clippy::too_many_arguments, clippy::missing_safety_doc, non_snake_case)]
        pub unsafe extern "C" fn #ident(#inputs) #output {
            // A name no parameter has.
            let zlocm_entry = crate::dispatch::load(&crate::#table.#entry, &crate::#table.registration);
            // SAFETY: the entry holds a function of this signature: `table_*` or a tool's wrapper of it.
            unsafe {
                let zlocm_entry: unsafe extern "C" fn(#(#types),*) #output = ::std::mem::transmute(zlocm_entry);
                zlocm_entry(#(#args),*)
            }
        }
    }
}

/// HIP's dispatch tables: their types, with hip_api_trace.hpp's layout (`size`, then one function address per
/// field), statics holding each export's body (`table_<name>`; `seen` the generated exports, the others in
/// `crate::extra`), and `dispatch_entry` for the tests.
fn dispatch_tables(tables: &HipTables, seen: &BTreeSet<String>, exports: &BTreeSet<&str>) -> proc_macro2::TokenStream {
    let mut out = proc_macro2::TokenStream::new();
    let mut names: Vec<&str> = tables.fields.iter().map(|f| f.table.as_str()).collect();
    names.dedup();
    let mut arms = Vec::new();
    for name in names {
        let fields: Vec<_> = tables.fields.iter().filter(|f| f.table == name).collect();
        let ty = quote::format_ident!("{}", name);
        let table = table_static(name);
        let idents: Vec<_> = fields.iter().map(|f| quote::format_ident!("{}", f.field)).collect();
        let values = fields.iter().map(|f| {
            let body = quote::format_ident!("table_{}", f.function);
            if seen.contains(&f.function) {
                quote!(crate::dispatch::Entry::new(#body as *mut ::std::ffi::c_void))
            } else if exports.contains(f.function.as_str()) {
                quote!(crate::dispatch::Entry::new(crate::extra::#body as *mut ::std::ffi::c_void))
            } else {
                quote!(crate::dispatch::Entry::new(::std::ptr::null_mut()))
            }
        });
        // AMD's runtime's names for the tables (HIP_DEFINE_DISPATCH_TABLE_INFO of hip_api_trace.cpp).
        let library = match name {
            "HipDispatchTable" => "hip",
            "HipCompilerDispatchTable" => "hip_compiler",
            "HipToolsDispatchTable" => "hip_tools",
            _ => panic!("api-tables.txt: unknown table {name}"),
        };
        let cname = syn::LitCStr::new(&std::ffi::CString::new(library).unwrap(), proc_macro2::Span::call_site());
        let import = quote::format_ident!("rocprofiler_register_import_{}", library);
        let doc = format!("hip_api_trace.hpp's `{name}`.");
        let size = 8 * (1 + fields.len());
        out.extend(quote! {
            #[doc = #doc]
            #[doc(hidden)]
            #[repr(C)]
            #[allow(non_snake_case)]
            pub struct #ty {
                pub size: usize,
                #(pub #idents: crate::dispatch::Entry,)*
                /// Not part of the C table: its registration with rocprofiler-register.
                pub registration: crate::dispatch::Registration,
            }
            #[doc(hidden)]
            pub static #table: #ty = #ty {
                size: ::std::mem::offset_of!(#ty, registration),
                #(#idents: #values,)*
                registration: crate::dispatch::Registration::new(#cname, crate::dispatch::#import, || {
                    &raw const #table as *mut ::std::ffi::c_void
                }),
            };
            const _: () = assert!(::std::mem::offset_of!(#ty, registration) == #size);
        });
        for f in &fields {
            let (function, field) = (&f.function, quote::format_ident!("{}", f.field));
            arms.push(quote!(#function => Some((&#table.#field, &#table.registration))));
        }
    }
    let defines = &tables.defines;
    let define = |n: &str| -> u32 { defines.get(n).and_then(|v| v.parse().ok()).unwrap_or_else(|| panic!("{n}")) };
    // rocprofiler-register's version of the library as AMD's runtime computes it (hipamd/src/CMakeLists.txt):
    // ROCPROFILER_REGISTER_COMPUTE_VERSION_3(HIP_VERSION_MAJOR, HIP_VERSION_MINOR, 0).
    let version = define("HIP_VERSION_MAJOR") * 10000 + define("HIP_VERSION_MINOR") * 100;
    out.extend(quote! {
        /// The library version AMD's runtime registers its tables with.
        pub(crate) const HIP_ROCP_REG_VERSION: u32 = #version;
        /// The entry of a dispatch table that holds `function` (its name in the library, `hipChooseDeviceR0600` for
        /// `hipChooseDevice_fn`), with its table's registration.
        #[doc(hidden)]
        pub fn dispatch_entry(
            function: &str,
        ) -> Option<(&'static crate::dispatch::Entry, &'static crate::dispatch::Registration)> {
            match function { #(#arms,)* _ => None }
        }
    });
    out
}

/// `#[dispatched]` on a function of `crate::extra` that libamdhip64 exports (`#[unsafe(no_mangle)]` or
/// `#[unsafe(export_name = "...")]`) and that HIP's dispatch tables hold: the function becomes the body
/// (`table_<name>`, not exported), and the export calls through the table entry, as `hip_entry_points!`'s do.
#[proc_macro_attribute]
pub fn dispatched(_: TokenStream, item: TokenStream) -> TokenStream {
    let mut f = syn::parse_macro_input!(item as syn::ItemFn);
    let mut symbol = None;
    f.attrs.retain(|a| {
        if !a.path().is_ident("unsafe") {
            return true;
        }
        match a.parse_args::<syn::Meta>() {
            Ok(syn::Meta::Path(p)) if p.is_ident("no_mangle") => symbol = Some(f.sig.ident.to_string()),
            Ok(syn::Meta::NameValue(nv)) if nv.path.is_ident("export_name") => {
                if let syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(s), .. }) = &nv.value {
                    symbol = Some(s.value());
                }
            }
            _ => return true,
        }
        false
    });
    let symbol = symbol.expect("#[dispatched] goes on a function exported by #[unsafe(no_mangle)] or export_name");
    let tables = hip_tables();
    let field = tables.field(&symbol).unwrap_or_else(|| panic!("no HIP dispatch table holds {symbol}"));
    let body = quote::format_ident!("table_{}", symbol);
    let ident = &f.sig.ident;
    let export_ident = quote::format_ident!("export_{}", f.sig.ident);
    let export =
        dispatched_export(field, quote!(#[unsafe(export_name = #symbol)]), &export_ident, &f.sig.inputs, &f.sig.output);
    quote! {
        // The body keeps the C name it was exported by.
        #[allow(non_snake_case)]
        #f
        #[allow(non_snake_case, unused_imports)]
        pub(crate) use self::#ident as #body;
        #export
    }
    .into()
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
        false,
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
/// in the optional last list, written by the crate itself. A function whose first argument is `handle` calls
/// through `crate::entry::call_on(name, crate::entry::HandleArg::address(&handle), f)`, which runs it in the
/// handle's context.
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
        true,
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
/// `miopenStatusNotImplemented`. An implemented function of `log-functions.txt` first logs its call
/// (`crate::log::call`, when `crate::log::calls()`) and its driver command (`crate::logcmd::cmd`, when
/// `crate::log::cmds()`), as that file says; one written by hand logs itself.
#[proc_macro]
pub fn dnn_entry_points(input: TokenStream) -> TokenStream {
    let HipLists(implemented, by_hand) = syn::parse_macro_input!(input as HipLists);
    let exports = exports(MIOPEN_EXPORTS);
    let log = miopen_log();
    let (mut out, seen) = entry_points_traced(
        MIOPEN_RS,
        &exports,
        &implemented,
        &BTreeSet::new(),
        &quote!(crate::miopen),
        &quote!(crate::entry),
        false,
        None,
        None,
        &|name| log.get(name).map(|l| l.prelude()).unwrap_or_default(),
    );
    for name in log.keys() {
        assert!(
            implemented.contains(name) || by_hand.contains(name),
            "{name} is in log-functions.txt but not implemented"
        );
    }
    for (k, name) in exports.iter().filter(|n| !seen.contains(**n) && !by_hand.contains(**n)).enumerate() {
        let ident = quote::format_ident!("zlocm_miopen_stub_{k}");
        out.extend(quote! {
            #[unsafe(export_name = #name)]
            pub extern "C" fn #ident() -> u32 { crate::entry::unimplemented::<u32>(#name) }
        });
    }
    out.into()
}

/// `solver_entry_points!([gebrd, gels, ...])`: every C function libhipsolver exports, as `hip_entry_points!` makes
/// them, each implemented in `crate::imp` (a function missing there fails the build). A typed function,
/// `hipsolver[Dn|Sp]<p>[<p>]<routine>...` whose routine starts with a name of the list (`<p>` the precision: S, D, C
/// or Z, doubled for gels and gesv), calls `crate::imp::{typed, dn, sp}::<routine...>::<T>` (by its API: the regular
/// one, hipsolverDn or hipsolverSp) with `T` the precision's type; any other calls `crate::imp::<name>`. Arguments
/// are converted by `crate::entry::Arg`; those on a `handle` (the first argument) call through
/// `crate::entry::call_on`, as `sparse_entry_points!`'s do.
#[proc_macro]
pub fn solver_entry_points(input: TokenStream) -> TokenStream {
    let routines = syn::parse_macro_input!(input as Implemented).0;
    let exports = exports(HIPSOLVER_EXPORTS);
    let mut out = proc_macro2::TokenStream::new();
    let mut seen = BTreeSet::new();
    let mut used = BTreeSet::new();
    for item in items(SOLVER_RS) {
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
            let call = match solver_typed(&name, &routines) {
                Some((module, precision, routine, stem)) => {
                    used.insert(stem);
                    let module = quote::format_ident!("{}", module);
                    let routine = quote::format_ident!("{}", routine);
                    let t = match precision {
                        'S' => quote!(f32),
                        'D' => quote!(f64),
                        'C' => quote!(hipFloatComplex),
                        _ => quote!(hipDoubleComplex),
                    };
                    quote!(crate::imp::#module::#routine::<#t>(#(crate::entry::Arg::arg(#args)),*))
                }
                None => quote!(crate::imp::#ident(#(crate::entry::Arg::arg(#args)),*)),
            };
            let body = match args.first().filter(|a| *a == "handle") {
                // A call on a handle: `entry::call_on` runs it in the handle's context.
                Some(handle) => quote!(crate::entry::call_on::<#ret>(
                    #name, crate::entry::HandleArg::address(&#handle), || unsafe { #call }
                )),
                None => quote!(crate::entry::call::<#ret>(#name, || unsafe { #call })),
            };
            out.extend(quote! {
                #[unsafe(no_mangle)]
                #[allow(clippy::too_many_arguments, clippy::missing_safety_doc, unused_unsafe)]
                pub unsafe extern "C" fn #ident(#inputs) #output { #body }
            });
        }
    }
    for name in &exports {
        assert!(seen.contains(*name), "{name} is exported by libhipsolver but not declared");
    }
    for routine in &routines {
        assert!(used.contains(routine), "{routine} is listed as a routine but no export is one");
    }
    out.into()
}

/// The module (`typed`, `dn` or `sp`), precision, routine (what follows the precision) and listed routine it starts
/// with of a typed hipSOLVER function name.
fn solver_typed(name: &str, routines: &BTreeSet<String>) -> Option<(&'static str, char, String, String)> {
    let rest = name.strip_prefix("hipsolver")?;
    for (api, module) in [("Dn", "dn"), ("Sp", "sp"), ("", "typed")] {
        let Some(q) = rest.strip_prefix(api) else { continue };
        let mut chars = q.chars();
        let Some(p) = chars.next().filter(|p| "SDCZ".contains(*p)) else { continue };
        let tail = chars.as_str();
        let routine = tail.strip_prefix(p).unwrap_or(tail);
        if let Some(stem) = routines.iter().find(|r| {
            routine.starts_with(r.as_str())
                && !routine[r.len()..].starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        }) {
            return Some((module, p, routine.to_string(), stem.clone()));
        }
    }
    None
}

/// `module, "DECLARATIONS", "EXPORTS", [implemented functions]` and optionally `, [data the crate defines]`
struct LibraryLists(Ident, syn::LitStr, syn::LitStr, BTreeSet<String>, BTreeSet<String>);

impl Parse for LibraryLists {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let module = input.parse::<Ident>()?;
        input.parse::<Token![,]>()?;
        let rs = input.parse::<syn::LitStr>()?;
        input.parse::<Token![,]>()?;
        let list = input.parse::<syn::LitStr>()?;
        input.parse::<Token![,]>()?;
        let implemented = input.parse::<Implemented>()?.0;
        let data = if input.parse::<Option<Token![,]>>()?.is_some() && !input.is_empty() {
            input.parse::<Implemented>()?.0
        } else {
            BTreeSet::new()
        };
        Ok(Self(module, rs, list, implemented, data))
    }
}

/// `library_entry_points!(hipfft, "../zlocm-fft-sys/src/fft.rs", "exports-hipfft.txt", [hipfftCreate, ...])`: the
/// functions a math library exports (the list, one name a line, `#` comments), each defined with its signature from
/// the generated declarations (both paths relative to the calling crate's directory). Those of the list call
/// `crate::<module>::<name>` through `crate::<module>::call`, which also provides `FromC`; any other calls
/// `crate::<module>::unimplemented`. An export without a declaration fails the build, but for the data of the last
/// list, which the crate defines itself (`#[unsafe(no_mangle)]` statics, as librocrand's `rocrand_h_*` tables).
#[proc_macro]
pub fn library_entry_points(input: TokenStream) -> TokenStream {
    let LibraryLists(module, rs, list, implemented, data) = syn::parse_macro_input!(input as LibraryLists);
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
    let (mut out, seen) = entry_points(&rs_text, &exports, &implemented, &BTreeSet::new(), &imp, &imp, false);
    for name in exports.iter().filter(|n| !data.contains(**n)) {
        assert!(seen.contains(*name), "{name} is exported but not declared in {rs_path}");
    }
    // Rebuilds when either file changes.
    out.extend(quote! {
        const _: &[u8] = include_bytes!(#rs_path);
        const _: &[u8] = include_bytes!(#list_path);
    });
    out.into()
}

/// A traced argument of a HIP API (a field of its member of `hip_api_data_t`'s `args`, `__val` copies left out):
/// its name, and whether it is a C string, which the trace holds a copy of (`strdup`, as `hip_prof_str.h`'s
/// `INIT_<api>_CB_ARGS_DATA` makes it).
type Traced = std::collections::BTreeMap<String, Vec<(Ident, bool)>>;

/// The traced arguments of each HIP API `hip_api_data_t` has a member for, from the declarations `rs`.
fn traced_arguments(rs: &str) -> Traced {
    let items = items(rs);
    let mut structs = std::collections::BTreeMap::new();
    let mut members = Vec::new();
    for item in &items {
        match item {
            Item::Struct(s) => {
                let fields: Vec<_> = s
                    .fields
                    .iter()
                    .filter_map(|f| {
                        let name = f.ident.clone()?;
                        let ty = &f.ty;
                        let cstr = quote!(#ty).to_string().replace(' ', "") == "*const::std::os::raw::c_char";
                        (!name.to_string().ends_with("__val")).then_some((name, cstr))
                    })
                    .collect();
                structs.insert(s.ident.to_string(), fields);
            }
            Item::Union(u) if u.ident == "hip_api_data_s__bindgen_ty_1" => {
                for f in &u.fields.named {
                    let ty = &f.ty;
                    members.push((f.ident.as_ref().expect("named").to_string(), quote!(#ty).to_string()));
                }
            }
            _ => {}
        }
    }
    members.into_iter().filter_map(|(api, ty)| Some((api, structs.get(&ty)?.clone()))).collect()
}

/// The definitions of the functions `rs` declares that `exports` lists, and their names. With `on_handle`, an
/// implemented function whose first argument is `handle` calls `entry::call_on` with it.
fn entry_points(
    rs: &str,
    exports: &BTreeSet<&str>,
    implemented: &BTreeSet<String>,
    unsupported: &BTreeSet<String>,
    imp: &proc_macro2::TokenStream,
    entry: &proc_macro2::TokenStream,
    on_handle: bool,
) -> (proc_macro2::TokenStream, BTreeSet<String>) {
    entry_points_traced(rs, exports, implemented, unsupported, imp, entry, on_handle, None, None, &|_| {
        Default::default()
    })
}

/// `entry_points`; with `traced`, an implemented or unsupported function with traced arguments reports itself to
/// HIP's tracer (`crate::tracer::Api`) as AMD's runtime does (`HIP_INIT_API`), its arguments in their order. With
/// `tables`, a function a dispatch table holds is defined as its body, `table_<name>`, and an export that calls
/// through the entry (`dispatched_export`).
/// `prelude` gives, for an implemented function's name, what runs before its call.
#[allow(clippy::too_many_arguments)]
fn entry_points_traced(
    rs: &str,
    exports: &BTreeSet<&str>,
    implemented: &BTreeSet<String>,
    unsupported: &BTreeSet<String>,
    imp: &proc_macro2::TokenStream,
    entry: &proc_macro2::TokenStream,
    on_handle: bool,
    traced: Option<&Traced>,
    tables: Option<&HipTables>,
    prelude: &dyn Fn(&str) -> proc_macro2::TokenStream,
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
            let handle = args.first().filter(|a| on_handle && *a == "handle");
            // The tracer's report of this call, made before the call and closed when it returns.
            let trace = traced.and_then(|t| t.get(&name)).map(|fields| {
                assert!(
                    fields.len() == args.len() || fields.is_empty(),
                    "{name}: {} traced arguments for {} parameters",
                    fields.len(),
                    args.len()
                );
                let id = quote::format_ident!("HIP_API_ID_{}", name);
                let sets = fields.iter().zip(&args).map(|((field, cstr), arg)| {
                    if *cstr {
                        quote!(a.#ident.#field = crate::tracer::copy_c_str(#arg as *const ::std::ffi::c_char);)
                    } else {
                        quote!(a.#ident.#field = crate::tracer::field(#arg);)
                    }
                });
                quote! {
                    let mut trace = crate::tracer::Api::new();
                    let _trace = trace.enter(#id, |a| { #(#sets)* });
                }
            });
            let trace = trace.unwrap_or_default();
            let body = if let (Some(handle), true) = (handle, implemented.contains(&name)) {
                // A call on a handle: `entry::call_on` runs it in the handle's context.
                quote!(#entry::call_on::<#ret>(#name, #entry::HandleArg::address(&#handle), || unsafe {
                    #imp::#ident(#(#entry::FromC::from_c(#args)),*)
                }))
            } else if implemented.contains(&name) {
                // Each argument as the implementation takes it (`entry::FromC`).
                let prelude = prelude(&name);
                quote!(#entry::call::<#ret>(#name, || {
                    #prelude
                    unsafe {
                        #trace
                        #imp::#ident(#(#entry::FromC::from_c(#args)),*)
                    }
                }))
            } else if unsupported.contains(&name) {
                assert!(ret.to_string() == "hipError_t", "{name} is listed as unsupported but returns {ret}");
                quote!({ #entry::call::<#ret>(#name, || { #trace #(let _ = #args;)* hipErrorNotSupported }) })
            } else {
                quote!({ #(let _ = #args;)* #entry::unimplemented::<#ret>(#name) })
            };
            match tables.and_then(|t| t.field(&name)) {
                Some(field) => {
                    let table_ident = quote::format_ident!("table_{}", name);
                    out.extend(quote! {
                        #[allow(clippy::too_many_arguments, clippy::missing_safety_doc, non_snake_case)]
                        unsafe extern "C" fn #table_ident(#inputs) #output { #body }
                    });
                    out.extend(dispatched_export(field, quote!(#[unsafe(no_mangle)]), ident, inputs, output));
                }
                None => out.extend(quote! {
                    #[unsafe(no_mangle)]
                    #[allow(clippy::too_many_arguments, clippy::missing_safety_doc)]
                    pub unsafe extern "C" fn #ident(#inputs) #output { #body }
                }),
            }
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
/// (`crate::arg::Strided`), and `1` for `batch_count` where the function has none, through
/// `crate::entry::call_logged` with its scalar arguments named (name, C type, `crate::entry::LogArg`) for rocSOLVER's
/// logger. Every other function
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
                        // the named scalar arguments, for rocSOLVER's logger (pointers are never logged)
                        let named = params.iter().filter(|(_, ty)| !matches!(ty, syn::Type::Ptr(_))).map(|(n, ty)| {
                            let (s, ty) = (n.to_string(), ty.to_token_stream().to_string());
                            quote!((#s, #ty, crate::entry::LogArg::log_arg(#n)))
                        });
                        quote!(crate::entry::call_logged(#name, || [#(#named),*], || unsafe {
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
/// the exports named in the list (undeclared ones and variadic ones) are written by hand, and C++ ones (`_Z`) are
/// the library's C++ code's. Every export is defined.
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
    let exports: BTreeSet<&str> = list
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_whitespace().next())
        .filter(|n| !n.starts_with("_Z"))
        .collect();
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

/// `implementation => [exported, ...]`, each optionally followed by `: Body` (a variant of `entry::Body`),
/// comma-separated.
struct Implementations(Vec<(Ident, Vec<Ident>, Option<Ident>)>);

impl Parse for Implementations {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut out = Vec::new();
        while !input.is_empty() {
            let imp = input.parse::<Ident>()?;
            input.parse::<Token![=>]>()?;
            let content;
            bracketed!(content in input);
            let names = Punctuated::<Ident, Token![,]>::parse_terminated(&content)?;
            let body = if input.peek(Token![:]) {
                input.parse::<Token![:]>()?;
                Some(input.parse::<Ident>()?)
            } else {
                None
            };
            out.push((imp, names.into_iter().collect(), body));
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }
        Ok(Self(out))
    }
}

/// `rocsparse_entry_points!(csrmv => [rocsparse_scsrmv, rocsparse_dcsrmv], csrsv_clear => [rocsparse_csrsv_clear]:
/// Plain)`: in the invoking module (which has `zlocm_rocsparse_sys::*` in scope), each exported function listed
/// with the signature rocSPARSE's header declares, calling the module's function named before it with every
/// argument converted by `entry::FromC`, inside `entry::call_entry` with its `entry::Entry`: the C name, the
/// header's parameter names (by which argument checks name and number the argument they refuse, as rocSPARSE's
/// `ROCSPARSE_CHECKARG*` macros do), the shape of rocSPARSE's C function (`entry::Body`, `Wrapper` unless given)
/// and the invocation's place. One implementation serves several exports when it is
/// generic over the types that tell them apart (`csrmv::<T>` for `rocsparse_[sdcz]csrmv`).
#[proc_macro]
pub fn rocsparse_entry_points(input: TokenStream) -> TokenStream {
    let Implementations(list) = syn::parse_macro_input!(input as Implementations);
    let exports = exports(ROCSPARSE_EXPORTS);
    let mut by_name = std::collections::BTreeMap::new();
    for (imp, names, body) in &list {
        for name in names {
            let name = name.to_string();
            assert!(exports.contains(name.as_str()), "{name} is not exported by librocsparse");
            let body = body.clone().unwrap_or_else(|| Ident::new("Wrapper", imp.span()));
            assert!(by_name.insert(name.clone(), (imp.clone(), body)).is_none(), "{name} is listed twice");
        }
    }
    let mut out = proc_macro2::TokenStream::new();
    for item in items(ROCSPARSE_RS) {
        let Item::ForeignMod(block) = item else { continue };
        for f in block.items {
            let ForeignItem::Fn(f) = f else { continue };
            let Some((imp, body)) = by_name.remove(&f.sig.ident.to_string()) else { continue };
            let name = f.sig.ident.to_string();
            let (ident, inputs, output) = (&f.sig.ident, &f.sig.inputs, &f.sig.output);
            let ret = match output {
                ReturnType::Default => quote!(()),
                ReturnType::Type(_, t) => quote!(#t),
            };
            let args: Vec<Ident> = inputs
                .iter()
                .filter_map(|a| match a {
                    FnArg::Typed(p) => match &*p.pat {
                        Pat::Ident(i) => Some(i.ident.clone()),
                        _ => None,
                    },
                    FnArg::Receiver(_) => None,
                })
                .collect();
            let params = args.iter().map(Ident::to_string);
            out.extend(quote! {
                #[unsafe(no_mangle)]
                #[allow(clippy::too_many_arguments, clippy::missing_safety_doc)]
                pub unsafe extern "C" fn #ident(#inputs) #output {
                    const ENTRY: crate::entry::Entry = crate::entry::Entry {
                        name: #name,
                        params: &[#(#params),*],
                        body: crate::entry::Body::#body,
                        file: file!(),
                        line: line!(),
                    };
                    crate::entry::call_entry::<#ret>(&ENTRY, || unsafe {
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

/// A function of `zlocm-dnn/log-functions.txt`: the lines MIOpen's `MIOPEN_LOG_FUNCTION` prints for it (its
/// `__PRETTY_FUNCTION__` and the arguments, each line under the condition before it, the last unconditional) and the
/// handler of its driver command with that handler's arguments.
struct LogFn {
    lines: Vec<(Option<LogCondition>, String, Vec<LogItem>)>,
    cmd: Option<(String, Vec<LogItem>)>,
}

/// The condition of a variant of a function's log lines: the argument of that name is one of the values.
type LogCondition = (String, Vec<i64>);

/// An argument as MIOpen names it, and the expression of the entry point's arguments it is: an argument, `nullptr`,
/// or `pointer[length]` (an array MIOpen copies into a vector or `logger::CArray`).
struct LogItem(String, String);

impl LogItem {
    fn parse(s: &str) -> Self {
        match s.split_once('=') {
            Some((l, e)) => Self(l.trim().into(), e.trim().into()),
            None => Self(s.trim().into(), s.trim().into()),
        }
    }

    /// `(label, &value as &dyn crate::log::Arg)`.
    fn tokens(&self) -> proc_macro2::TokenStream {
        let label = &self.0;
        let ident = |s: &str| Ident::new(s, proc_macro2::Span::call_site());
        let value = if self.1 == "nullptr" {
            quote!(std::ptr::null::<std::ffi::c_void>())
        } else if let Some((p, n)) = self.1.strip_suffix(']').and_then(|e| e.split_once('[')) {
            let (p, n) = (ident(p), ident(n));
            quote!(crate::log::Array(#p, #n as i64))
        } else {
            let a = ident(&self.1);
            quote!(#a)
        };
        quote!((#label, &#value as &dyn crate::log::Arg))
    }
}

impl LogFn {
    /// The logging that runs before the call.
    fn prelude(&self) -> proc_macro2::TokenStream {
        let mut calls = quote!();
        for (cond, pretty, items) in self.lines.iter().rev() {
            let items = items.iter().map(LogItem::tokens);
            let call = quote!(crate::log::call(#pretty, &[#(#items),*]););
            calls = match cond {
                None => call,
                Some((arg, values)) => {
                    let a = Ident::new(arg, proc_macro2::Span::call_site());
                    quote!(if [#(#values),*].contains(&(#a as i64)) { #call } else { #calls })
                }
            };
        }
        let cmd = self.cmd.as_ref().map(|(handler, items)| {
            let items = items.iter().map(LogItem::tokens);
            quote!(if crate::log::cmds() { crate::logcmd::cmd(#handler, &[#(#items),*]); })
        });
        let calls = (!self.lines.is_empty()).then(|| quote!(if crate::log::calls() { #calls }));
        quote!(#calls #cmd)
    }
}

/// `log-functions.txt` by function: tab-separated name, pretty function, arguments, condition (`arg=v|v`, or empty)
/// and the driver command (`handler: arguments`, or empty), `#` comments.
fn miopen_log() -> std::collections::BTreeMap<String, LogFn> {
    let mut m = std::collections::BTreeMap::<String, LogFn>::new();
    for line in MIOPEN_LOG.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        let f: Vec<&str> = line.split('\t').collect();
        assert!(f.len() >= 5, "log-functions.txt: {line}");
        let items = |s: &str| s.split(", ").filter(|s| !s.is_empty()).map(LogItem::parse).collect::<Vec<_>>();
        let e = m.entry(f[0].into()).or_insert(LogFn { lines: Vec::new(), cmd: None });
        let cond = f[3].split_once('=').map(|(a, v)| {
            (a.to_string(), v.split('|').map(|v| v.parse().expect("log-functions.txt: condition")).collect())
        });
        if f[2] != "-" {
            e.lines.push((cond, f[1].into(), items(f[2])));
        }
        if let Some((h, a)) = f[4].split_once(": ") {
            e.cmd = Some((h.into(), items(a.trim())));
        }
    }
    m
}
