//! Callers must depend on `typedef-core` and `typecast-core`, plus `typecast-binary` for `binary` and
//! `typecast-json` for `json`.

mod codecs;
mod input;

use proc_macro::TokenStream;
use syn::parse_macro_input;

use crate::input::SchemaInput;

/// The folder is relative to `CARGO_MANIFEST_DIR`, or to environment variable `NAME` for a leading `$NAME/`.
#[proc_macro]
pub fn include_schema(input: TokenStream) -> TokenStream {
    parse_macro_input!(input as SchemaInput)
        .expand()
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
