mod analysis;
mod validations;

use std::cell::RefCell;
use std::collections::HashSet;

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::Path;
use typecast_binary_layout::{BinaryLayout, FieldPlan};
use typecast_rs::RustImportMinorBuilder;
use typedef_rs::{ImportModuleTable, RustTypeMapper, RustValidation};
use typedef_schema::TypeShape;

use crate::BinaryLayoutCodec;
use crate::binary::ref_ident::RefIdent;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Value,
    Reference,
    /// Input-borrowed value for notification handlers.
    Ref,
}

pub struct BinaryTypeMapper<'a> {
    codec: &'a dyn BinaryLayoutCodec,
    layout: &'a BinaryLayout<'a>,
    rust: RustTypeMapper<'a>,
    validation: RustValidation<'a>,
    import_minors: RustImportMinorBuilder<'a>,
    path_names: RefCell<HashSet<&'a str>>,
}

impl<'a> BinaryTypeMapper<'a> {
    /// # Panics
    ///
    /// When `layout` has another flag width than `codec`.
    pub fn new(
        codec: &'a dyn BinaryLayoutCodec,
        layout: &'a BinaryLayout<'a>,
        types: Option<&'a Path>,
    ) -> Self {
        let schema = layout.schema();

        assert_eq!(
            layout.flag_width(),
            codec.flag_width(),
            "the layout has the codec's flag width"
        );

        Self {
            codec,
            layout,
            rust: RustTypeMapper::new(schema, types),
            validation: RustValidation::new(schema, layout.requirements()),
            import_minors: RustImportMinorBuilder::new(schema, layout.additions()),
            path_names: RefCell::default(),
        }
    }

    #[must_use]
    pub fn with_imports(mut self, imports: &'a ImportModuleTable) -> Self {
        self.rust = self.rust.with_imports(imports);

        self
    }

    pub fn codec(&self) -> &'a dyn BinaryLayoutCodec {
        self.codec
    }

    pub fn layout(&self) -> &'a BinaryLayout<'a> {
        self.layout
    }

    pub fn rust(&self) -> &RustTypeMapper<'a> {
        &self.rust
    }

    pub fn validation(&self) -> &RustValidation<'a> {
        &self.validation
    }

    pub fn import_minors(&self) -> &RustImportMinorBuilder<'a> {
        &self.import_minors
    }

    pub fn map_declared_ref(&self, name: &str) -> TokenStream2 {
        let ty = self.rust.map_sibling_type(name, &name.to_ref_ident());

        quote!(#ty<'a>)
    }

    pub fn map_cow_type(&self, ty: &TypeShape<'_>) -> TokenStream2 {
        match ty {
            TypeShape::String(_) => quote!(::std::borrow::Cow<'a, str>),
            TypeShape::List(item, _) => {
                let item = self.rust.map_type(item);

                quote!(::std::borrow::Cow<'a, [#item]>)
            }
            TypeShape::Nullable(inner) => {
                let inner = self.map_cow_type(inner);

                quote!(::std::option::Option<#inner>)
            }
            _ => self.rust.map_type(ty),
        }
    }

    pub fn map_reference(&self, ty: &TypeShape<'_>) -> TokenStream2 {
        match ty {
            TypeShape::String(_) => quote!(&'a str),
            TypeShape::Bytes(_) => quote!(&'a [u8]),
            TypeShape::List(item, _) => {
                let item = self.map_reference(item);

                quote!(::std::vec::Vec<#item>)
            }
            TypeShape::Record { key, value, .. } => {
                let (key, value) = (self.map_reference(key), self.map_reference(value));

                quote!(::std::collections::BTreeMap<#key, #value>)
            }
            TypeShape::Nullable(inner) => {
                let inner = self.map_reference(inner);

                quote!(::std::option::Option<#inner>)
            }
            TypeShape::Struct(name) | TypeShape::Union(name) if !self.is_plain(ty) => {
                self.map_declared_ref(name)
            }
            _ => self.rust.map_type(ty),
        }
    }

    pub fn to_owned_value(
        &self,
        value: &TokenStream2,
        ty: &TypeShape<'_>,
        form: Form,
    ) -> TokenStream2 {
        match ty {
            TypeShape::String(_) if form == Form::Reference => {
                quote!(::std::borrow::Cow::Owned(::std::string::String::from(#value)))
            }
            TypeShape::String(_) => quote!(::std::string::String::from(#value)),
            TypeShape::Bytes(_) => quote!(::typedef_core::Bytes(::std::vec::Vec::from(#value))),
            TypeShape::List(item, _) => {
                let list = if self.is_plain(item) {
                    value.clone()
                } else {
                    let item = self.to_owned_value(&quote!(item), item, Form::Value);

                    quote! {
                        ::std::iter::Iterator::collect(
                            ::std::iter::Iterator::map(::std::iter::IntoIterator::into_iter(#value), |item| #item),
                        )
                    }
                };

                if form == Form::Reference {
                    quote!(::std::borrow::Cow::Owned(#list))
                } else {
                    list
                }
            }
            TypeShape::Record {
                key: key_shape,
                value: value_shape,
                ..
            } => {
                let key = self.to_owned_value(&quote!(key), key_shape, Form::Value);
                let entry = self.to_owned_value(&quote!(value), value_shape, Form::Value);

                quote! {
                    ::std::iter::Iterator::collect(
                        ::std::iter::Iterator::map(::std::iter::IntoIterator::into_iter(#value), |(key, value)| {
                            (#key, #entry)
                        }),
                    )
                }
            }
            TypeShape::Nullable(inner) => {
                let inner = self.to_owned_value(&quote!(value), inner, form);

                quote!(::std::option::Option::map(#value, |value| #inner))
            }
            TypeShape::Struct(_) | TypeShape::Union(_) if !self.is_plain(ty) => {
                quote!((#value).into_owned())
            }
            _ => value.clone(),
        }
    }

    pub fn map_field(&self, field: &FieldPlan<'_>, form: Form) -> TokenStream2 {
        let ty = match form {
            Form::Value => self.rust.map_type(&field.ty),
            Form::Reference => self.map_cow_type(&field.ty),
            Form::Ref => self.map_reference(&field.ty),
        };

        if field.field.optional {
            quote!(::std::option::Option<#ty>)
        } else {
            ty
        }
    }
}
