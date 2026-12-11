use proc_macro::TokenStream;
use proc_macro2::Span;
use quote::quote;
use syn::{
    ItemFn, ReturnType, Type, parse, parse_macro_input
};

trait ItemFnExt {
    fn validate_entry_sig(&self) -> bool;
}

impl ItemFnExt for ItemFn {
    fn validate_entry_sig(&self) -> bool {
        self.sig.constness.is_none()
            && self.sig.asyncness.is_none()
            && self.sig.abi.is_none()
            && self.sig.generics.params.is_empty()
            && self.sig.generics.where_clause.is_none()
            && self.sig.variadic.is_none()
            && self.sig.inputs.len() == 0
            && match self.sig.output {
                ReturnType::Default => false,
                ReturnType::Type(_, ref ty) => match &**ty {
                    Type::Path(_) => true,
                    _ => false,
                },
            }
    }
}

/// Defines the entry point of the program.
///
/// The function must have the following signature: `[unsafe] fn() -> almond_rt::ExitCode`.
///
/// The entry point must be defined once in the entire application, including all crates.
///
/// ``` no_run
/// #[almond_rt::entry]
/// fn main() -> almond_rt::ExitCode {
///     almond_rt::syscalls::print_number(1337);
///
///     return ExitCode::from(69);
/// }
/// ```
#[proc_macro_attribute]
pub fn entry(args: TokenStream, input: TokenStream) -> TokenStream {
    let f = parse_macro_input!(input as ItemFn);

    if !f.validate_entry_sig() {
        return parse::Error::new(
            f.sig.ident.span(),
            "The `#[entry]` function must have the signature `[unsafe] fn() -> almond_rt::ExitCode`",
        )
        .to_compile_error()
        .into();
    }

    if !args.is_empty() {
        return parse::Error::new(Span::call_site(), "`#[entry]` accepts no arguments")
            .to_compile_error()
            .into();
    }

    let attrs = f.attrs;
    let vis = f.vis;
    let safety = f.sig.safety;
    let name = f.sig.ident;
    let stmts = f.block.stmts;

    quote!(
        #[unsafe(export_name = "main")]
        #(#attrs)*
        #vis #safety extern "Rust" fn #name() -> ::almond_rt::ExitCode {
            #(#stmts)*
        }
    )
    .into()
}
