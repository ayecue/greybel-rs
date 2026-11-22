use proc_macro2::TokenStream;
use typedef_schema::TypeDeclaration;

/// What a codec, such as typecast's binary codec, adds to each declared type: its trait implementations and any
/// companion types.
pub trait RustCodec {
    fn generate_type_items(&self, declaration: &TypeDeclaration) -> TokenStream;
}
