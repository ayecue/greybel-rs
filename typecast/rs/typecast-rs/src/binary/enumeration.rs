use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use typecast_binary_layout::MemberPlan;
use typedef_rs::RustIdent;

use super::BinaryCodec;

impl BinaryCodec<'_> {
    pub(super) fn generate_enumeration(name: &str, members: &[MemberPlan<'_>]) -> TokenStream2 {
        let ident = name.to_pascal_ident();
        let guard = members.iter().any(|plan| plan.since > 0).then(|| {
            let idents = members
                .iter()
                .map(|plan| plan.member.name.to_pascal_ident());
            let since_values = members.iter().map(|plan| plan.since);

            quote! {
                let since = match self {
                    #(Self::#idents => #since_values,)*
                };
                if writer.minor() < since {
                    return ::std::result::Result::Err(::typecast_binary::Error::Encode(::typecast_binary::EncodeFailure::Unavailable));
                }
            }
        });
        let validated_decode = Self::generate_validated_decode(&quote!(#ident), None);

        quote! {
            impl ::typecast_core::Encode<::typecast_binary::Binary> for #ident {
                fn encode(&self, writer: &mut ::typecast_binary::BinaryWriter) -> ::std::result::Result<(), ::typecast_binary::Error> {
                    #guard
                    writer.write_u32(u32::from(*self));
                    ::std::result::Result::Ok(())
                }
            }

            impl ::typecast_core::Decode<::typecast_binary::Binary> for #ident {
                fn decode(reader: &mut ::typecast_binary::BinaryReader<'_>) -> ::std::result::Result<Self, ::typecast_binary::Error> {
                    let value = reader.read_u32()?;
                    Self::try_from(value).map_err(|value| ::typecast_binary::Error::Decode(::typecast_binary::DecodeFailure::UnknownMember { value, name: #name }))
                }
            }

            #validated_decode
        }
    }
}
