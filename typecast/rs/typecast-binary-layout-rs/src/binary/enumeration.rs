use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use typecast_binary_layout::MemberPlan;
use typedef_rs::RustIdent;

use super::BinaryCodec;

impl BinaryCodec<'_> {
    pub(super) fn generate_enumeration(
        &self,
        name: &str,
        members: &[MemberPlan<'_>],
    ) -> TokenStream2 {
        let crate_path = self.types.codec().crate_path();
        let codec_path = self.types.codec().codec_path();
        let reader_path = self.types.codec().reader_path();
        let writer_path = self.types.codec().writer_path();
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
                    return ::std::result::Result::Err(#crate_path::Error::Encode(#crate_path::EncodeFailure::Unavailable));
                }
            }
        });
        let validated_decode = self.generate_validated_decode(&quote!(#ident), None);

        quote! {
            impl ::typecast_core::Encode<#codec_path> for #ident {
                fn encode(&self, writer: &mut #writer_path) -> ::std::result::Result<(), #crate_path::Error> {
                    #guard
                    writer.write_u32(u32::from(*self));
                    ::std::result::Result::Ok(())
                }
            }

            impl ::typecast_core::Decode<#codec_path> for #ident {
                fn decode(reader: &mut #reader_path<'_>) -> ::std::result::Result<Self, #crate_path::Error> {
                    let value = reader.read_u32()?;
                    Self::try_from(value).map_err(|value| #crate_path::Error::Decode(#crate_path::DecodeFailure::UnknownMember { value, name: #name }))
                }
            }

            #validated_decode
        }
    }
}
