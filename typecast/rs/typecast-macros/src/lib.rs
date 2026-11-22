//! `include_schema!`: the Rust declarations of one major of a folder of `.schema` files with the codecs named, as
//! typedef-rs and typecast-rs generate them. The crate calling it depends on typedef-core and typecast-core, plus
//! typecast-binary for `binary` and typecast-json for `json`.

mod codecs;
mod input;

use proc_macro::TokenStream;
use syn::parse_macro_input;

use crate::input::SchemaInput;

/// Declares the types and constants of the newest minor of a major with the codecs named, read from a folder relative
/// to `CARGO_MANIFEST_DIR` or to the environment variable a leading `$NAME/` names:
/// `include_schema!("$SCHEMAS/greybel", major = 1, codecs = [json])`.
#[proc_macro]
pub fn include_schema(input: TokenStream) -> TokenStream {
    parse_macro_input!(input as SchemaInput)
        .expand()
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
