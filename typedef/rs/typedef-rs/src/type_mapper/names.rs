use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::Ident;
use typedef_schema::{DocumentationRef, Name};

/// A declared name as a Rust identifier.
pub trait RustIdent {
    /// The name as written, raw when it is a keyword.
    fn to_ident(&self) -> Ident;

    fn to_pascal_ident(&self) -> Ident;

    fn to_snake_ident(&self) -> Ident;

    /// The local a pattern binds the field of this name to.
    fn to_binding_ident(&self) -> Ident;
}

impl RustIdent for str {
    fn to_ident(&self) -> Ident {
        match self {
            "self" | "Self" | "crate" | "super" => {
                Ident::new(&format!("{self}_"), Span::call_site())
            }
            _ => syn::parse_str::<Ident>(self)
                .unwrap_or_else(|_| Ident::new_raw(self, Span::call_site())),
        }
    }

    fn to_pascal_ident(&self) -> Ident {
        Name::of_pascal(self).to_pascal().to_ident()
    }

    fn to_snake_ident(&self) -> Ident {
        Name::of_snake(self).to_snake().to_ident()
    }

    fn to_binding_ident(&self) -> Ident {
        format_ident!("field_{}", self)
    }
}

/// Documentation as `#[doc]` attributes.
pub trait RustDocumentation {
    fn to_doc_attributes(&self) -> TokenStream;
}

impl RustDocumentation for DocumentationRef {
    fn to_doc_attributes(&self) -> TokenStream {
        let lines = self.lines().iter().map(|line| format!(" {line}"));

        quote! { #(#[doc = #lines])* }
    }
}
