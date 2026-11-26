mod derive_set;
pub(crate) mod names;

use std::cell::RefCell;
use std::collections::HashSet;

pub use derive_set::DeriveSet;
use proc_macro2::{Literal, TokenStream};
use quote::{format_ident, quote};
use syn::Path;
use typedef_schema::{Field, Import, NumberKind, Schema, TypeShape, Value};

use crate::input::imports::ImportModuleTable;
use crate::type_mapper::names::RustIdent;

pub struct RustTypeMapper<'s> {
    schema: &'s Schema,
    types: Option<&'s Path>,
    imports: Option<&'s ImportModuleTable>,
    path_names: RefCell<HashSet<&'s str>>,
}

impl<'s> RustTypeMapper<'s> {
    #[must_use]
    pub fn new(schema: &'s Schema, types: Option<&'s Path>) -> Self {
        Self {
            schema,
            types,
            imports: None,
            path_names: RefCell::default(),
        }
    }

    #[must_use]
    pub fn with_imports(mut self, imports: &'s ImportModuleTable) -> Self {
        self.imports = Some(imports);

        self
    }

    #[must_use]
    pub fn schema(&self) -> &'s Schema {
        self.schema
    }

    #[must_use]
    pub fn resolve_shape(&self, ty: &'s typedef_schema::TypeRef) -> TypeShape<'s> {
        self.schema.resolve_shape(ty)
    }

    #[must_use]
    pub fn map_declared_type(&self, name: &str) -> TokenStream {
        self.map_sibling_type(name, &Import::strip_alias(name).to_ident())
    }

    #[must_use]
    pub fn map_sibling_type(&self, name: &str, ident: &syn::Ident) -> TokenStream {
        match self.resolve_module(name) {
            Some(module) => quote!(#module::#ident),
            None => quote!(#ident),
        }
    }

    #[must_use]
    pub fn is_import(&self, name: &str) -> bool {
        self.schema
            .find_declaration(name)
            .is_some_and(|declaration| declaration.origin.is_some())
    }

    fn resolve_module(&self, name: &str) -> Option<&'s Path> {
        let origin = self
            .schema
            .find_declaration(name)
            .and_then(|declaration| declaration.origin.as_ref());

        match origin {
            Some(origin) => self
                .imports
                .and_then(|imports| imports.find(&origin.schema)),
            None => self.types,
        }
    }

    #[must_use]
    pub fn map_type(&self, shape: &TypeShape<'_>) -> TokenStream {
        match shape {
            TypeShape::Bool => quote!(bool),
            TypeShape::Char => quote!(char),
            TypeShape::String(_) => quote!(::std::string::String),
            TypeShape::Bytes(_) => quote!(::typedef_core::Bytes),
            TypeShape::Number(NumberKind::Fixed32, _) => quote!(::typedef_core::Fixed32),
            TypeShape::Number(NumberKind::Fixed64, _) => quote!(::typedef_core::Fixed64),
            TypeShape::Number(kind, _) => {
                let ident = format_ident!("{}", kind.keyword());

                quote!(#ident)
            }
            TypeShape::List(item, _) => {
                let item = self.map_type(item);

                quote!(::std::vec::Vec<#item>)
            }
            TypeShape::Record { key, value, .. } => {
                let (key, value) = (self.map_type(key), self.map_type(value));

                quote!(::std::collections::BTreeMap<#key, #value>)
            }
            TypeShape::Nullable(inner) => {
                let inner = self.map_type(inner);

                quote!(::std::option::Option<#inner>)
            }
            TypeShape::Struct(name) | TypeShape::Union(name) | TypeShape::Enumeration(name) => {
                self.map_declared_type(name)
            }
        }
    }

    #[must_use]
    pub fn map_field(&self, field: &'s Field) -> TokenStream {
        let ty = self.map_type(&self.resolve_shape(&field.ty));

        Self::wrap_optional(field, ty)
    }

    #[must_use]
    pub fn wrap_optional(field: &Field, ty: TokenStream) -> TokenStream {
        if field.optional {
            quote!(::std::option::Option<#ty>)
        } else {
            ty
        }
    }

    #[must_use]
    pub fn map_value(&self, value: &Value, shape: &TypeShape<'_>) -> TokenStream {
        match (value, shape) {
            (Value::Null, _) => quote!(::std::option::Option::None),
            (_, TypeShape::Nullable(inner)) => {
                let inner = self.map_value(value, inner);

                quote!(::std::option::Option::Some(#inner))
            }
            (Value::Bool(value), _) => quote!(#value),
            (Value::Char(value), _) => quote!(#value),
            (Value::Text(value), _) => quote!(::std::convert::Into::into(#value)),
            (Value::Integer(value), TypeShape::Number(NumberKind::Fixed32, _)) => {
                let value = Literal::u32_unsuffixed(Self::narrow(*value));

                quote!(::typedef_core::Fixed32(#value))
            }
            (Value::Integer(value), TypeShape::Number(NumberKind::Fixed64, _)) => {
                let value = Literal::u64_unsuffixed(Self::narrow(*value));

                quote!(::typedef_core::Fixed64(#value))
            }
            (Value::Integer(value), TypeShape::Number(kind, _)) => Self::map_integer(*value, *kind),
            (Value::Float(value), TypeShape::Number(NumberKind::F32, _)) => {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "an f32 literal rounds to the nearest f32, as Rust's own does"
                )]
                let value = Literal::f32_suffixed(*value as f32);

                quote!(#value)
            }
            (Value::Float(value), _) => {
                let value = Literal::f64_suffixed(*value);

                quote!(#value)
            }
            (Value::Member { name, .. }, TypeShape::Enumeration(enumeration)) => {
                let ty = self.map_declared_type(enumeration);
                let member = name.to_ident();

                quote!(#ty::#member)
            }
            (Value::List(items), TypeShape::List(item, _)) => {
                let items = items.iter().map(|value| self.map_value(value, item));

                quote!(::std::convert::Into::into(::std::vec![#(#items),*]))
            }
            (Value::Record(entries), TypeShape::Record { key, value, .. }) => {
                let entries = entries.iter().map(|(entry_key, entry_value)| {
                    let (entry_key, entry_value) = (
                        self.map_value(entry_key, key),
                        self.map_value(entry_value, value),
                    );

                    quote!((#entry_key, #entry_value))
                });

                quote!(::std::collections::BTreeMap::from([#(#entries),*]))
            }
            (Value::StructDefaults, TypeShape::Struct(_)) => {
                quote!(::std::default::Default::default())
            }
            _ => unreachable!("SchemaCheck verifies that values match their types"),
        }
    }

    #[must_use]
    pub fn map_constant_type(&self, shape: &TypeShape<'_>) -> TokenStream {
        match shape {
            TypeShape::String(_) => quote!(&str),
            _ => self.map_type(shape),
        }
    }

    #[must_use]
    pub fn map_constant_value(&self, value: &Value, shape: &TypeShape<'_>) -> TokenStream {
        match value {
            Value::Text(text) => quote!(#text),
            _ => self.map_value(value, shape),
        }
    }

    fn narrow<T: TryFrom<i128>>(value: i128) -> T {
        T::try_from(value)
            .ok()
            .expect("SchemaCheck verifies that literals are within their types")
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "an integer literal of a float type rounds to the nearest float, as Rust's own does"
    )]
    fn map_integer(value: i128, kind: NumberKind) -> TokenStream {
        let literal = match kind {
            NumberKind::U8 => Literal::u8_suffixed(Self::narrow(value)),
            NumberKind::U16 => Literal::u16_suffixed(Self::narrow(value)),
            NumberKind::U32 => Literal::u32_suffixed(Self::narrow(value)),
            NumberKind::U64 => Literal::u64_suffixed(Self::narrow(value)),
            NumberKind::I8 => Literal::i8_suffixed(Self::narrow(value)),
            NumberKind::I16 => Literal::i16_suffixed(Self::narrow(value)),
            NumberKind::I32 => Literal::i32_suffixed(Self::narrow(value)),
            NumberKind::I64 => Literal::i64_suffixed(Self::narrow(value)),
            NumberKind::F32 => Literal::f32_suffixed(value as f32),
            NumberKind::F64 => Literal::f64_suffixed(value as f64),
            NumberKind::Fixed32 | NumberKind::Fixed64 => unreachable!("fixed integers wrap"),
        };

        quote!(#literal)
    }
}
