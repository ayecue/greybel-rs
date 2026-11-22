use proc_macro2::TokenStream;
use quote::quote;
use typedef_schema::{Member, TypeDeclaration};

use super::RustDeclarationBuilder;
use crate::type_mapper::DeriveSet;
use crate::type_mapper::names::{RustDocumentation, RustIdent};

impl<'s> RustDeclarationBuilder<'_, 's> {
    pub(super) fn generate_enumeration(
        &self,
        declaration: &'s TypeDeclaration,
        members: &'s [Member],
    ) -> TokenStream {
        let docs = declaration.docs.to_doc_attributes();
        let ident = declaration.name.to_pascal_ident();
        let derives = Self::generate_derive_attribute(DeriveSet::ALL);
        let variants = members.iter().map(|member| {
            let docs = member.docs.to_doc_attributes();
            let ident = member.name.to_pascal_ident();

            quote! { #docs #ident }
        });
        let idents: Vec<_> = members
            .iter()
            .map(|member| member.name.to_pascal_ident())
            .collect();
        let texts: Vec<String> = members
            .iter()
            .map(|member| declaration.to_item_text(&member.name))
            .collect();
        let enumeration = &declaration.name;
        let values: Vec<u32> = Member::resolve_values(members)
            .map(|(value, _)| value)
            .collect();
        let validatable = Self::generate_validatable_impl(&quote!(#ident), None, &quote!());
        let enumeration_tags = self.tags.generate_tags(&declaration.tags);
        let member_values = Member::resolve_values(members).map(|(value, member)| {
            let ident = member.name.to_pascal_ident();
            let name = &member.name;
            let tags = self.tags.generate_tags(&member.tags);

            quote! {
                Self::#ident => ::typedef_core::ValueRef::Member { name: #name, value: #value, tags: #tags },
            }
        });

        quote! {
            #docs
            #derives
            #[derive(::std::cmp::PartialOrd, ::std::cmp::Ord)]
            #[repr(u32)]
            pub enum #ident {
                #(#variants = #values,)*
            }

            impl ::std::convert::From<#ident> for u32 {
                fn from(value: #ident) -> Self {
                    value as u32
                }
            }

            impl ::std::convert::TryFrom<u32> for #ident {
                type Error = u32;

                fn try_from(value: u32) -> ::std::result::Result<Self, u32> {
                    ::std::result::Result::Ok(match value {
                        #(#values => Self::#idents,)*
                        value => return ::std::result::Result::Err(value),
                    })
                }
            }

            #validatable

            impl ::typedef_core::Metadata for #ident {
                const TAGS: &'static [::typedef_core::Tag] = #enumeration_tags;
            }

            impl ::typedef_core::RecordKey for #ident {
                fn as_key(&self) -> &str {
                    match *self {
                        #(Self::#idents => #texts,)*
                    }
                }
            }

            impl ::std::str::FromStr for #ident {
                type Err = ::typedef_core::MemberTextError;

                fn from_str(text: &str) -> ::std::result::Result<Self, Self::Err> {
                    ::std::result::Result::Ok(match text {
                        #(#texts => Self::#idents,)*
                        text => return ::std::result::Result::Err(::typedef_core::MemberTextError::new(text, #enumeration)),
                    })
                }
            }

            impl ::typedef_core::AsValueRef for #ident {
                fn as_value_ref(&self) -> ::typedef_core::ValueRef<'_> {
                    match *self {
                        #(#member_values)*
                    }
                }
            }
        }
    }
}
