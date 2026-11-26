use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use typedef_schema::TypeShape;

use super::{BinaryTypeMapper, Form};

impl BinaryTypeMapper<'_> {
    pub fn generate_validated_read(
        &self,
        shape: &TypeShape<'_>,
        position: Option<usize>,
        form: Form,
    ) -> TokenStream2 {
        let is_borrowed_form = form == Form::Ref;

        if !self.validation.requires(shape) {
            return if is_borrowed_form {
                quote!(::typecast_core::BorrowDecode::<
                    '_,
                    ::typecast_binary::Binary,
                >::decode_ref(reader)?)
            } else {
                quote!(::typecast_core::Decode::<::typecast_binary::Binary>::decode(reader)?)
            };
        }

        let validation = self.validation.generate_validation(shape);
        let field_position = position
            .map(|position| quote!(.map_err(|error| error.prepend_field_position(#position))));
        let read = if is_borrowed_form {
            quote!(::typecast_core::BorrowDecode::<'_, ::typecast_binary::Binary>::decode_ref_with_validation(
                reader,
                &VALIDATION
            ))
        } else {
            quote!(::typecast_core::ValidatedDecode::<::typecast_binary::Binary>::decode_with_validation(
                reader,
                &VALIDATION
            ))
        };

        quote! {{
            const VALIDATION: ::typedef_core::Validation = #validation;
            #read #field_position?
        }}
    }
}
