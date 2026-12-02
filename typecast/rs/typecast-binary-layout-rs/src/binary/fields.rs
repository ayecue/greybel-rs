use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::Ident;
use typecast_binary_layout::{Bit, FieldPlan, FieldValue, FieldsPlan};
use typedef_rs::RustIdent;
use typedef_schema::{Field, FillSource};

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

    pub fn generate_write(&self, access: impl Fn(&Field) -> TokenStream2) -> TokenStream2 {
        let blocks = self.plan.blocks.iter().map(|block| {
            let flags = if block.flags.is_empty() {
                TokenStream2::new()
            } else {
                let units = self.types.codec().generate_flag_units(block.flags.len());
                let write_flags = self.types.codec().generate_flags_write();
                let sets = block
                    .fields
                    .iter()
                    .map(|field| self.generate_flag_assignments(field, &access(field.field)));

                quote! {
                    #units
                    #(#sets)*
                    #write_flags
                }
            };
            let values = block
                .fields
                .iter()
                .map(|field| self.generate_value_write(field, &access(field.field)));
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

    pub fn generate_read(&self) -> TokenStream2 {
        let blocks = self.plan.blocks.iter().map(|block| {
            let flags = if block.flags.is_empty() {
                TokenStream2::new()
            } else {
                let masks = block
                    .flags
                    .iter()
                    .map(|mask| self.types.codec().generate_flag_mask(*mask));

                quote! { let flags = [#(reader.read_flags(#masks)?),*]; }
            };
            let fields = block.fields.iter().map(|field| {
                let binding = field.field.name.to_binding_ident();
                let ty = self.types.map_field(field, self.form);
                let value = self.generate_value_read(field);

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
            let absent_values = block
                .fields
                .iter()
                .map(|field| self.generate_absent_value(field));

            quote! {
                let (#(#bindings,)*) = if reader.minor() >= #since {
                    #flags
                    #(#fields)*
                    (#(#bindings,)*)
                } else {
                    (#(#absent_values,)*)
                };
            }
        });

        quote! { #(#blocks)* }
    }

    fn generate_absent_value(&self, field: &FieldPlan<'_>) -> TokenStream2 {
        let Some(fill) = &field.field.fill else {
            return match &field.default {
                Some(default) => self.types.rust().map_value(default, &field.ty),
                None => quote!(::std::option::Option::None),
            };
        };
        let schema = self.types.rust().schema();
        let map_literal = |literal| {
            let value = schema
                .resolve_value(literal, &field.field.ty)
                .expect("a fill literal has the field's type");

            self.types.rust().map_value(&value, &field.ty)
        };

        match fill {
            FillSource::Constant(literal) => map_literal(literal),
            FillSource::Copy(source) => {
                let source = source.to_binding_ident();

                quote!(::std::clone::Clone::clone(&#source))
            }
            FillSource::Map {
                field: source,
                values,
            } => {
                let source_field = self
                    .plan
                    .fields()
                    .find(|candidate| candidate.field.name == *source)
                    .expect("a fill source is a field of the same struct")
                    .field;
                let source_shape = schema.resolve_shape(&source_field.ty);
                let binding = source.to_binding_ident();
                let branches = values.iter().map(|(from, to)| {
                    let from = schema
                        .resolve_value(from, &source_field.ty)
                        .expect("a map key has the source field's type");
                    let pattern = self.types.rust().map_value(&from, &source_shape);
                    let value = map_literal(to);

                    quote!(#pattern => #value,)
                });

                quote!(match #binding { #(#branches)* })
            }
        }
    }

    pub fn generate_owned_initializers(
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

    pub fn generate_initializers(&self) -> TokenStream2 {
        let fields = self.plan.fields().map(|field| {
            let ident = field.field.name.to_snake_ident();
            let binding = field.field.name.to_binding_ident();

            quote! { #ident: #binding }
        });

        quote! { #(#fields),* }
    }

    fn find_flag(field: &FieldPlan<'_>) -> Option<Bit> {
        match field.value {
            FieldValue::Flag(bit) => Some(bit),
            _ => None,
        }
    }

    fn generate_flag_assignments(
        &self,
        field: &FieldPlan<'_>,
        access: &TokenStream2,
    ) -> TokenStream2 {
        let leaf = |value: &TokenStream2| match Self::find_flag(field) {
            Some(bit) => {
                let set = self.generate_flag_assignment(bit);

                quote! { if *(#value) { #set } }
            }
            None => TokenStream2::new(),
        };
        let flag = Self::find_flag(field).is_some();
        let non_null = |value: &TokenStream2| match field.presence.non_null {
            Some(bit) => {
                let set = self.generate_flag_assignment(bit);

                Self::generate_if_some(value, flag, &set, &leaf(&quote!(value)))
            }
            None => leaf(value),
        };

        match field.presence.present {
            Some(bit) => {
                let set = self.generate_flag_assignment(bit);
                let uses_value = flag || field.presence.non_null.is_some();

                Self::generate_if_some(access, uses_value, &set, &non_null(&quote!(value)))
            }
            None => non_null(access),
        }
    }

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

    fn generate_value_write(&self, field: &FieldPlan<'_>, access: &TokenStream2) -> TokenStream2 {
        let codec_path = self.types.codec().codec_path();

        if Self::find_flag(field).is_some() {
            return TokenStream2::new();
        }

        let leaf = |value: &TokenStream2| {
            self.types.import_minors().generate_write(
                &field.field.ty,
                quote! { ::typecast_core::Encode::<#codec_path>::encode(#value, writer)?; },
            )
        };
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

    fn generate_value_read(&self, field: &FieldPlan<'_>) -> TokenStream2 {
        let leaf = match Self::find_flag(field) {
            Some(bit) => self.generate_flag_test(bit),
            None => self.types.import_minors().generate_read(
                &field.field.ty,
                self.types.generate_validated_read(
                    field.ty.non_null(),
                    Some(field.position),
                    self.form,
                ),
            ),
        };
        let non_null = match field.presence.non_null {
            Some(bit) => self.generate_when_set(bit, &leaf),
            None => leaf,
        };

        match field.presence.present {
            Some(bit) => self.generate_when_set(bit, &non_null),
            None => non_null,
        }
    }

    fn generate_flag_assignment(&self, bit: Bit) -> TokenStream2 {
        let Bit { unit, mask } = bit;
        let mask = self.types.codec().generate_flag_mask(mask);

        quote! { flags[#unit] |= #mask; }
    }

    fn generate_flag_test(&self, bit: Bit) -> TokenStream2 {
        let Bit { unit, mask } = bit;
        let mask = self.types.codec().generate_flag_mask(mask);

        quote! { flags[#unit] & #mask != 0 }
    }

    fn generate_when_set(&self, bit: Bit, value: &TokenStream2) -> TokenStream2 {
        let flag_test = self.generate_flag_test(bit);

        quote! {
            if #flag_test {
                ::std::option::Option::Some(#value)
            } else {
                ::std::option::Option::None
            }
        }
    }
}
