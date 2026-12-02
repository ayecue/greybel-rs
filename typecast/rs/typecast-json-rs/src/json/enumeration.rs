use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use typedef_rs::RustIdent;
use typedef_schema::{Member, TypeDeclaration};

use super::JsonCodec;

impl JsonCodec<'_> {
    pub(super) fn generate_enumeration(
        &self,
        declaration: &TypeDeclaration,
        members: &[Member],
    ) -> TokenStream2 {
        let name = &declaration.name;
        let ident = name.to_pascal_ident();
        let idents: Vec<_> = members
            .iter()
            .map(|member| member.name.to_pascal_ident())
            .collect();
        let keys: Vec<_> = members
            .iter()
            .map(|member| declaration.to_item_text(&member.name))
            .collect();
        let guard = members
            .iter()
            .any(|member| self.additions.resolve_member_minor(member) > 0)
            .then(|| {
                let since_values = members.iter().map(|member| self.additions.resolve_member_minor(member));

                quote! {
                    let since = match self {
                        #(Self::#idents => #since_values,)*
                    };
                    if writer.minor() < since {
                        return ::std::result::Result::Err(::typecast_json::Error::Encode(::typecast_json::EncodeFailure::Unavailable));
                    }
                }
            });
        let validated_decode = Self::generate_validated_decode(&ident);

        quote! {
            impl ::typecast_core::Encode<::typecast_json::Json> for #ident {
                fn encode(&self, writer: &mut ::typecast_json::JsonWriter) -> ::std::result::Result<(), ::typecast_json::Error> {
                    #guard
                    writer.write_string(match self {
                        #(Self::#idents => #keys,)*
                    });
                    ::std::result::Result::Ok(())
                }
            }

            impl ::typecast_json::JsonKey for #ident {
                fn decode_key(key: &str) -> ::std::result::Result<Self, ::typecast_json::DecodeFailure> {
                    ::std::result::Result::Ok(match key {
                        #(#keys => Self::#idents,)*
                        member => {
                            return ::std::result::Result::Err(::typecast_json::DecodeFailure::UnknownMember {
                                member: ::std::borrow::ToOwned::to_owned(member),
                                name: #name,
                                members: &[#(#keys),*],
                            });
                        }
                    })
                }
            }

            impl ::typecast_core::Decode<::typecast_json::Json> for #ident {
                fn decode(reader: &mut ::typecast_json::JsonReader<'_>) -> ::std::result::Result<Self, ::typecast_json::Error> {
                    let text = reader.read_str()?;

                    <Self as ::typecast_json::JsonKey>::decode_key(&text).map_err(|failure| reader.fail(failure))
                }
            }

            #validated_decode
        }
    }
}
