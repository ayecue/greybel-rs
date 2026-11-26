//! Callers depend on typedef-core; codecs come from typecast-macros' `include_schema!`.

mod input;

use proc_macro::TokenStream;
use syn::parse_macro_input;

use crate::input::SchemaInput;

/// Declares the newest minor of `major`; the folder is relative to `CARGO_MANIFEST_DIR` or to the environment
/// variable of a leading `$NAME/`.
#[proc_macro]
pub fn include_schema(input: TokenStream) -> TokenStream {
    parse_macro_input!(input as SchemaInput)
        .expand()
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
