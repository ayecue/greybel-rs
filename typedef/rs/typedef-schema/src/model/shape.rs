use super::{Length, NumberKind, Range, Schema, StringRequirementContainer, TypeKind, TypeRef};

/// A type reference with its declared types resolved to struct, union or enumeration: the shape of its values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeShape<'d> {
    /// `bool`.
    Bool,
    /// `char`, one code point.
    Char,
    /// `string`, subject to its length and pattern.
    String(&'d StringRequirementContainer),
    /// `bytes`, subject to their length.
    Bytes(Length),
    /// A number of `kind`, subject to its bounds.
    Number(NumberKind, &'d Range),
    /// `list<T>`, subject to its item count.
    List(Box<Self>, Length),
    /// `record<K, V>`, subject to its entry count.
    Record {
        key: Box<Self>,
        value: Box<Self>,
        length: Length,
    },
    /// `T?`.
    Nullable(Box<Self>),
    /// A declared struct.
    Struct(&'d str),
    /// A declared union.
    Union(&'d str),
    /// A declared enumeration.
    Enumeration(&'d str),
}

impl<'d> TypeShape<'d> {
    pub(crate) fn of(schema: &'d Schema, ty: &'d TypeRef) -> Self {
        match ty {
            TypeRef::Bool => Self::Bool,
            TypeRef::Char => Self::Char,
            TypeRef::String(requirements) => Self::String(requirements),
            TypeRef::Bytes(length) => Self::Bytes(*length),
            TypeRef::Number(kind, bounds) => Self::Number(*kind, bounds),
            TypeRef::List(item, length) => Self::List(Box::new(Self::of(schema, item)), *length),
            TypeRef::Record { key, value, length } => Self::Record {
                key: Box::new(Self::of(schema, key)),
                value: Box::new(Self::of(schema, value)),
                length: *length,
            },
            TypeRef::Nullable(inner) => Self::Nullable(Box::new(Self::of(schema, inner))),
            TypeRef::Declared(name) => match schema.find_declaration(name).map(|it| &it.kind) {
                Some(TypeKind::Union(_)) => Self::Union(name),
                Some(TypeKind::Enumeration(_)) => Self::Enumeration(name),
                Some(TypeKind::Struct { .. }) | None => Self::Struct(name),
            },
        }
    }

    #[must_use]
    pub fn non_null(&self) -> &Self {
        match self {
            Self::Nullable(inner) => inner,
            _ => self,
        }
    }

    #[must_use]
    pub fn has_requirements(&self) -> bool {
        match self {
            Self::Bool | Self::Char | Self::Struct(_) | Self::Union(_) | Self::Enumeration(_) => {
                false
            }
            Self::String(requirements) => !requirements.is_any(),
            Self::Bytes(length) => !length.is_any(),
            Self::Number(_, bounds) => !bounds.is_any(),
            Self::List(item, length) => !length.is_any() || item.has_requirements(),
            Self::Record { key, value, length } => {
                !length.is_any() || key.has_requirements() || value.has_requirements()
            }
            Self::Nullable(inner) => inner.has_requirements(),
        }
    }

    #[must_use]
    pub fn declared_name(&self) -> Option<&'d str> {
        match self {
            Self::Struct(name) | Self::Union(name) | Self::Enumeration(name) => Some(name),
            _ => None,
        }
    }
}
