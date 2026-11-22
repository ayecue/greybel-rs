use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::Ident;
use typecast_binary_layout::{Bit, FieldPlan, FieldValue, FieldsPlan};
use typedef_rs::RustIdent;
use typedef_schema::Field;

use crate::type_mapper::{BinaryTypeMapper, Form};

pub struct FieldsCodec<'a> {
    types: &'a BinaryTypeMapper<'a>,
    plan: &'a FieldsPlan<'a>,
    form: Form,
}

impl<'a> FieldsCodec<'a> {
    pub fn new(types: &'a BinaryTypeMapper<'a>, plan: &'a FieldsPlan<'a>, form: Form) -> Self {
        Self { types, plan, form }
    }

    pub fn write(&self, access: impl Fn(&Field) -> TokenStream2) -> TokenStream2 {
        let blocks = self.plan.blocks.iter().map(|block| {
            let flags = if block.flags.is_empty() {
                TokenStream2::new()
            } else {
                let count = block.flags.len();
                let sets = block
                    .fields
                    .iter()
                    .map(|field| Self::set_flags(field, &access(field.field)));

                quote! {
                    let mut flags = [0_u8; #count];
                    #(#sets)*
                    writer.write_raw(&flags);
                }
            };
            let values = block
                .fields
                .iter()
                .map(|field| Self::write_value(field, &access(field.field)));
            let body_tokens = quote! {
                #flags
                #(#values)*
            };

            match block.since {
                0 => body_tokens,
                since => quote! {
                    if writer.minor() >= #since {
                        #body_tokens
                    }
                },
            }
        });

        quote! { #(#blocks)* }
    }

    pub fn read(&self) -> TokenStream2 {
        let blocks = self.plan.blocks.iter().map(|block| {
            let flags = if block.flags.is_empty() {
                TokenStream2::new()
            } else {
                let masks = &block.flags;

                quote! { let flags = [#(reader.read_flags(#masks)?),*]; }
            };
            let fields = block.fields.iter().map(|field| {
                let binding = field.field.name.to_binding_ident();
                let ty = self.types.map_field(field, self.form);
                let value = self.read_value(field);

                quote! { let #binding: #ty = #value; }
            });

            if block.since == 0 {
                return quote! {
                    #flags
                    #(#fields)*
                };
            }

            let since = block.since;
            let bindings: Vec<Ident> = block
                .fields
                .iter()
                .map(|field| field.field.name.to_binding_ident())
                .collect();
            let absent = block.fields.iter().map(|field| match &field.default {
                Some(default) => self.types.rust().map_value(default, &field.ty),
                None => quote!(::std::option::Option::None),
            });

            quote! {
                let (#(#bindings,)*) = if reader.minor() >= #since {
                    #flags
                    #(#fields)*
                    (#(#bindings,)*)
                } else {
                    (#(#absent,)*)
                };
            }
        });

        quote! { #(#blocks)* }
    }

    /// Returns field initializers converting borrowed `Ref` bindings to the owned representation selected by `form`.
    pub fn generate_owned_fields(
        &self,
        form: Form,
        access: impl Fn(&Field) -> TokenStream2,
    ) -> TokenStream2 {
        let fields = self.plan.fields().map(|field| {
            let ident = field.field.name.to_snake_ident();
            let value = access(field.field);
            let owned_expr = if field.field.optional {
                let owned_item = self.types.to_owned_value(&quote!(value), &field.ty, form);

                quote!(::std::option::Option::map(#value, |value| #owned_item))
            } else {
                self.types.to_owned_value(&value, &field.ty, form)
            };

            quote! { #ident: #owned_expr }
        });

        quote! { #(#fields),* }
    }

    pub fn construct(&self) -> TokenStream2 {
        let fields = self.plan.fields().map(|field| {
            let ident = field.field.name.to_snake_ident();
            let binding = field.field.name.to_binding_ident();

            quote! { #ident: #binding }
        });

        quote! { #(#fields),* }
    }

    fn flag(field: &FieldPlan<'_>) -> Option<Bit> {
        match field.value {
            FieldValue::Flag(bit) => Some(bit),
            _ => None,
        }
    }

    fn set_flags(field: &FieldPlan<'_>, access: &TokenStream2) -> TokenStream2 {
        let leaf = |value: &TokenStream2| match Self::flag(field) {
            Some(bit) => {
                let set = Self::set(bit);

                quote! { if *(#value) { #set } }
            }
            None => TokenStream2::new(),
        };
        let flag = Self::flag(field).is_some();
        let non_null = |value: &TokenStream2| match field.presence.non_null {
            Some(bit) => {
                let set = Self::set(bit);

                Self::generate_if_some(value, flag, &set, &leaf(&quote!(value)))
            }
            None => leaf(value),
        };

        match field.presence.present {
            Some(bit) => {
                let set = Self::set(bit);
                let uses_value = flag || field.presence.non_null.is_some();

                Self::generate_if_some(access, uses_value, &set, &non_null(&quote!(value)))
            }
            None => non_null(access),
        }
    }

    /// `if let Some(value) = option { set inner }`, or `if Option::is_some(option) { set }` when `inner` doesn't use
    /// `value`.
    fn generate_if_some(
        option: &TokenStream2,
        uses_value: bool,
        set: &TokenStream2,
        inner: &TokenStream2,
    ) -> TokenStream2 {
        if uses_value {
            quote! { if let ::std::option::Option::Some(value) = #option { #set #inner } }
        } else {
            quote! { if ::std::option::Option::is_some(#option) { #set } }
        }
    }

    fn write_value(field: &FieldPlan<'_>, access: &TokenStream2) -> TokenStream2 {
        if Self::flag(field).is_some() {
            return TokenStream2::new();
        }

        let leaf = |value: &TokenStream2| quote! { ::typecast_core::Encode::<::typecast_binary::Binary>::encode(#value, writer)?; };
        let non_null = |value: &TokenStream2| {
            if field.presence.non_null.is_some() {
                let leaf = leaf(&quote!(value));

                quote! { if let ::std::option::Option::Some(value) = #value { #leaf } }
            } else {
                leaf(value)
            }
        };

        if field.presence.present.is_some() {
            let non_null = non_null(&quote!(value));

            quote! { if let ::std::option::Option::Some(value) = #access { #non_null } }
        } else {
            non_null(access)
        }
    }

    fn read_value(&self, field: &FieldPlan<'_>) -> TokenStream2 {
        let leaf = match Self::flag(field) {
            Some(bit) => Self::is_set(bit),
            None => self.types.generate_validated_read(
                field.ty.non_null(),
                Some(field.position),
                self.form,
            ),
        };
        let non_null = match field.presence.non_null {
            Some(bit) => Self::generate_when_set(bit, &leaf),
            None => leaf,
        };

        match field.presence.present {
            Some(bit) => Self::generate_when_set(bit, &non_null),
            None => non_null,
        }
    }

    fn set(bit: Bit) -> TokenStream2 {
        let Bit { byte, mask } = bit;

        quote! { flags[#byte] |= #mask; }
    }

    fn is_set(bit: Bit) -> TokenStream2 {
        let Bit { byte, mask } = bit;

        quote! { flags[#byte] & #mask != 0 }
    }

    fn generate_when_set(bit: Bit, value: &TokenStream2) -> TokenStream2 {
        let is_set = Self::is_set(bit);

        quote! {
            if #is_set {
                ::std::option::Option::Some(#value)
            } else {
                ::std::option::Option::None
            }
        }
    }
}
