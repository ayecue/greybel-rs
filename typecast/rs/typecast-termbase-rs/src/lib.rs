use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use typecast_termbase_layout::{
    FieldPlan, FieldsPlan, MemberPlan, TermbaseLayout, TypeContent, VariantPlan,
};
use typedef_rs::{RustCodec, RustIdent, RustTypeMapper};
use typedef_schema::{Field, FillSource, Payload, TypeDeclaration};

pub struct TermbaseCodec<'a> {
    layout: &'a TermbaseLayout<'a>,
    rust: &'a RustTypeMapper<'a>,
}

impl<'a> TermbaseCodec<'a> {
    pub fn new(layout: &'a TermbaseLayout<'a>, rust: &'a RustTypeMapper<'a>) -> Self {
        Self { layout, rust }
    }

    fn generate_struct(
        &self,
        declaration: &TypeDeclaration,
        fields: &FieldsPlan<'_>,
    ) -> TokenStream2 {
        let ident = declaration.name.to_pascal_ident();
        let write = Self::generate_fields_write(fields, |field| {
            let ident = field.name.to_snake_ident();

            quote!(&self.#ident)
        });
        let read = self.generate_fields_read(fields);
        let initializers = Self::generate_initializers(fields);

        quote! {
            impl ::typecast_core::Encode<::typecast_termbase::Termbase> for #ident {
                fn encode(&self, writer: &mut ::typecast_termbase::TermbaseWriter) -> ::std::result::Result<(), ::typecast_termbase::Error> {
                    #write
                    ::std::result::Result::Ok(())
                }
            }

            impl ::typecast_core::Decode<::typecast_termbase::Termbase> for #ident {
                fn decode(reader: &mut ::typecast_termbase::TermbaseReader<'_>) -> ::std::result::Result<Self, ::typecast_termbase::Error> {
                    #read
                    ::std::result::Result::Ok(Self { #initializers })
                }
            }
        }
    }

    fn generate_union(
        &self,
        declaration: &TypeDeclaration,
        variants: &[VariantPlan<'_>],
    ) -> TokenStream2 {
        let ident = declaration.name.to_pascal_ident();
        let name = &declaration.name;
        let writes = variants.iter().map(|plan| {
            let index = plan.index;
            let guard = (plan.since > 0).then(|| {
                let since = plan.since;
                let item = format!("{name}.{}", plan.variant.name);

                quote! {
                    if writer.minor() < #since {
                        return ::std::result::Result::Err(writer.create_unavailable_error(#item, #since));
                    }
                }
            });
            let write = Self::generate_fields_write(&plan.fields, |field| {
                let binding = field.name.to_binding_ident();

                quote!(#binding)
            });
            let pattern = Self::generate_pattern(plan);

            quote! {
                #pattern => {
                    #guard
                    writer.write_integer(#index);
                    #write
                }
            }
        });
        let reads = variants.iter().map(|plan| {
            let index = plan.index;
            let pattern = Self::generate_pattern(plan);
            let read = self.generate_fields_read(&plan.fields);

            quote! {
                #index => {
                    #read
                    #pattern
                }
            }
        });

        quote! {
            impl ::typecast_core::Encode<::typecast_termbase::Termbase> for #ident {
                fn encode(&self, writer: &mut ::typecast_termbase::TermbaseWriter) -> ::std::result::Result<(), ::typecast_termbase::Error> {
                    match self {
                        #(#writes)*
                    }
                    ::std::result::Result::Ok(())
                }
            }

            impl ::typecast_core::Decode<::typecast_termbase::Termbase> for #ident {
                fn decode(reader: &mut ::typecast_termbase::TermbaseReader<'_>) -> ::std::result::Result<Self, ::typecast_termbase::Error> {
                    let index = <u32 as ::typecast_core::Decode<::typecast_termbase::Termbase>>::decode(reader)?;
                    let mut read = || -> ::std::result::Result<Self, ::typecast_termbase::Error> {
                        ::std::result::Result::Ok(match index {
                            #(#reads)*
                            index => {
                                return ::std::result::Result::Err(::typecast_termbase::Error::Decode(::typecast_termbase::DecodeFailure::UnknownVariant { index, name: #name }));
                            }
                        })
                    };
                    read().map_err(|error| error.with_variant(index))
                }
            }
        }
    }

    fn generate_enumeration(
        declaration: &TypeDeclaration,
        members: &[MemberPlan<'_>],
    ) -> TokenStream2 {
        let ident = declaration.name.to_pascal_ident();
        let failure = format!("is {{}}, not a member of `{}`", declaration.name);
        let guards = members.iter().filter(|plan| plan.since > 0).map(|plan| {
            let member = plan.member.name.to_pascal_ident();
            let since = plan.since;
            let item = format!("{}.{}", declaration.name, plan.member.name);

            quote! {
                if *self == Self::#member && writer.minor() < #since {
                    return ::std::result::Result::Err(writer.create_unavailable_error(#item, #since));
                }
            }
        });

        quote! {
            impl ::typecast_core::Encode<::typecast_termbase::Termbase> for #ident {
                fn encode(&self, writer: &mut ::typecast_termbase::TermbaseWriter) -> ::std::result::Result<(), ::typecast_termbase::Error> {
                    #(#guards)*
                    writer.write_integer(u32::from(*self));
                    ::std::result::Result::Ok(())
                }
            }

            impl ::typecast_core::Decode<::typecast_termbase::Termbase> for #ident {
                fn decode(reader: &mut ::typecast_termbase::TermbaseReader<'_>) -> ::std::result::Result<Self, ::typecast_termbase::Error> {
                    let value = <u32 as ::typecast_core::Decode<::typecast_termbase::Termbase>>::decode(reader)?;
                    Self::try_from(value).map_err(|value| reader.create_error(::std::format_args!(#failure, value)))
                }
            }
        }
    }

    fn generate_pattern(plan: &VariantPlan<'_>) -> TokenStream2 {
        let variant = plan.variant.name.to_pascal_ident();

        match plan.variant.payload {
            Payload::Fields(_) => {
                let bindings = plan.fields.fields().map(|field| {
                    let ident = field.field.name.to_snake_ident();
                    let binding = field.field.name.to_binding_ident();

                    quote!(#ident: #binding)
                });

                quote!(Self::#variant { #(#bindings),* })
            }
            Payload::Unit | Payload::Value(_) => quote!(Self::#variant),
        }
    }

    fn generate_fields_write(
        fields: &FieldsPlan<'_>,
        access: impl Fn(&Field) -> TokenStream2,
    ) -> TokenStream2 {
        let writes = fields.fields().map(|field| {
            let value = access(field.field);
            let write = if field.is_unit_list {
                quote! { writer.write_units(#value)?; }
            } else {
                quote! { ::typecast_core::Encode::<::typecast_termbase::Termbase>::encode(#value, writer)?; }
            };

            match field.since {
                0 => write,
                since => quote! {
                    if writer.minor() >= #since {
                        #write
                    }
                },
            }
        });

        quote! { #(#writes)* }
    }

    fn generate_fields_read(&self, fields: &FieldsPlan<'_>) -> TokenStream2 {
        let reads = fields.fields().map(|field| {
            let binding = field.field.name.to_binding_ident();
            let name = &field.field.name;
            let ty = self.rust.map_type(&field.ty);
            let read = if field.is_unit_list {
                quote!(reader.read_units()?)
            } else {
                quote!(::typecast_core::Decode::<::typecast_termbase::Termbase>::decode(reader)?)
            };

            if field.since == 0 {
                return quote! {
                    reader.enter_field(#name);
                    let #binding: #ty = #read;
                    reader.exit();
                };
            }

            let since = field.since;
            let absent = self.generate_absent_value(fields, field);

            quote! {
                let #binding: #ty = if reader.minor() >= #since {
                    reader.enter_field(#name);
                    let value = #read;
                    reader.exit();
                    value
                } else {
                    #absent
                };
            }
        });

        quote! { #(#reads)* }
    }

    /// The value of a field the data's minor doesn't have: its fill, else its default; the layout requires one.
    fn generate_absent_value(
        &self,
        fields: &FieldsPlan<'_>,
        field: &FieldPlan<'_>,
    ) -> TokenStream2 {
        let schema = self.layout.schema();
        let map_literal = |literal| {
            let value = schema
                .resolve_value(literal, &field.field.ty)
                .expect("a fill literal has the field's type");

            self.rust.map_value(&value, &field.ty)
        };

        match &field.field.fill {
            None => {
                let default = field
                    .default
                    .as_ref()
                    .expect("the layout requires a default or a fill of a later minor's field");

                self.rust.map_value(default, &field.ty)
            }
            Some(FillSource::Constant(literal)) => map_literal(literal),
            Some(FillSource::Copy(source)) => {
                let source = source.to_binding_ident();

                quote!(::std::clone::Clone::clone(&#source))
            }
            Some(FillSource::Map {
                field: source,
                values,
            }) => {
                let source_field = fields
                    .fields()
                    .find(|candidate| candidate.field.name == *source)
                    .expect("a fill source is a field of the same struct");
                let binding = source.to_binding_ident();
                let branches = values.iter().map(|(from, to)| {
                    let from = schema
                        .resolve_value(from, &source_field.field.ty)
                        .expect("a map key has the source field's type");
                    let pattern = self.rust.map_value(&from, &source_field.ty);
                    let value = map_literal(to);

                    quote!(#pattern => #value,)
                });

                quote!(match #binding { #(#branches)* })
            }
        }
    }

    fn generate_initializers(fields: &FieldsPlan<'_>) -> TokenStream2 {
        let initializers = fields.fields().map(|field| {
            let ident = field.field.name.to_snake_ident();
            let binding = field.field.name.to_binding_ident();

            quote!(#ident: #binding)
        });

        quote!(#(#initializers),*)
    }
}

impl RustCodec for TermbaseCodec<'_> {
    fn generate_type_items(&self, declaration: &TypeDeclaration) -> TokenStream2 {
        let plan = self
            .layout
            .find_type(&declaration.name)
            .expect("the layout has every declared type");

        match &plan.content {
            TypeContent::Struct(fields) => self.generate_struct(declaration, fields),
            TypeContent::Union(variants) => self.generate_union(declaration, variants),
            TypeContent::Enumeration(members) => Self::generate_enumeration(declaration, members),
        }
    }
}
