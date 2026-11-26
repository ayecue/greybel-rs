use proc_macro2::TokenStream;
use typedef_schema::TypeDeclaration;

pub trait RustCodec {
    fn generate_type_items(&self, declaration: &TypeDeclaration) -> TokenStream;
}
