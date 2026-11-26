use super::{
    DocumentationRef, FieldId, JSON_NAME_TAG, KEBAB_CASE_TAG, LOWER_CASE_TAG, Length, Literal,
    MemberId, Range, Span, StringRequirementContainer, TagList, TypeOrigin, VariantId,
};
use crate::Name;

/// Struct, union, or enumeration declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeDeclaration {
    pub docs: DocumentationRef,
    pub tags: TagList,
    pub name: String,
    /// The type of the previous major this type converts from and to.
    pub renames: Option<String>,
    /// Declaration kind and contents.
    pub kind: TypeKind,
    /// The struct this struct overlays, when a field tagged `@overlay` generated it.
    pub overlay: Option<String>,
    /// The schema the type is imported from.
    pub origin: Option<TypeOrigin>,
    pub(crate) span: Span,
}

impl TypeDeclaration {
    /// The name messages describe values of the type by: the struct an overlay overlays, or else the type's own name.
    #[must_use]
    pub fn message_name(&self) -> &str {
        self.overlay.as_deref().unwrap_or(&self.name)
    }

    /// The text a member or variant `name` of the declaration is written as: the text of its `@json_name`, else its
    /// name, or its name in kebab-case or lowercase when the declaration is tagged `@kebab_case` or `@lower_case`.
    #[must_use]
    pub fn to_item_text(&self, name: &str) -> String {
        if let Some(text) = self.find_item_json_name(name) {
            text.to_owned()
        } else if self.tags.has(KEBAB_CASE_TAG) {
            Name::of_pascal(name).to_kebab()
        } else if self.tags.has(LOWER_CASE_TAG) {
            Name::of_pascal(name).to_lower()
        } else {
            name.to_owned()
        }
    }

    /// Whether the members or variants are written in another case than their names, as `@kebab_case` and
    /// `@lower_case` write them.
    #[must_use]
    pub fn has_item_case(&self) -> bool {
        self.tags.has(KEBAB_CASE_TAG)
            || self.tags.has(LOWER_CASE_TAG)
            || self.item_tags().any(|tags| tags.has(JSON_NAME_TAG))
    }

    fn find_item_json_name(&self, name: &str) -> Option<&str> {
        let tags = match &self.kind {
            TypeKind::Enumeration(members) => {
                &members.iter().find(|member| member.name == name)?.tags
            }
            TypeKind::Union(variants) => {
                &variants.iter().find(|variant| variant.name == name)?.tags
            }
            TypeKind::Struct { .. } => return None,
        };

        match tags.find_all(JSON_NAME_TAG).next().map(|tag| &tag.value) {
            Some(Some(Literal::Text(text))) => Some(text),
            _ => None,
        }
    }

    fn item_tags(&self) -> impl Iterator<Item = &TagList> {
        let (members, variants) = match &self.kind {
            TypeKind::Enumeration(members) => (members.as_slice(), [].as_slice()),
            TypeKind::Union(variants) => ([].as_slice(), variants.as_slice()),
            TypeKind::Struct { .. } => ([].as_slice(), [].as_slice()),
        };

        members
            .iter()
            .map(|member| &member.tags)
            .chain(variants.iter().map(|variant| &variant.tags))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeKind {
    /// Struct fields, after those of the struct it extends, when it extends one.
    Struct {
        parent: Option<String>,
        fields: Vec<Field>,
    },
    /// Union variants.
    Union(Vec<Variant>),
    /// Enumeration members.
    Enumeration(Vec<Member>),
}

/// Struct, union variant, or message field declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// Declaration-order field ID.
    pub id: FieldId,
    pub docs: DocumentationRef,
    pub tags: TagList,
    pub name: String,
    /// The field of the previous major this field converts from and to.
    pub renames: Option<String>,
    /// Whether writers may omit this field.
    pub optional: bool,
    /// Whether struct fields are inline in the containing encoding.
    pub flatten: bool,
    pub ty: TypeRef,
    /// Default used when an older minor version omits this field.
    pub default: Option<Literal>,
    pub(crate) span: Span,
}

impl Field {
    /// The field's JSON key: the text of its `@json_name` tag, else its name in camelCase.
    #[must_use]
    pub fn to_json_key(&self) -> String {
        match self
            .tags
            .find_all(JSON_NAME_TAG)
            .next()
            .map(|tag| &tag.value)
        {
            Some(Some(Literal::Text(key))) => key.clone(),
            _ => Name::of_snake(&self.name).to_camel(),
        }
    }
}

/// Union variant declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    /// Declaration-order variant ID.
    pub id: VariantId,
    pub docs: DocumentationRef,
    pub tags: TagList,
    pub name: String,
    /// The variant of the previous major this variant converts from and to.
    pub renames: Option<String>,
    /// Variant payload.
    pub payload: Payload,
    pub(crate) span: Span,
}

/// Union variant payload.
#[derive(Debug, Clone, PartialEq)]
pub enum Payload {
    /// Variant has no payload.
    Unit,
    /// One typed value.
    Value(TypeRef),
    Fields(Vec<Field>),
}

/// Enumeration member declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct Member {
    /// Declaration-order member ID.
    pub id: MemberId,
    pub docs: DocumentationRef,
    pub tags: TagList,
    pub name: String,
    /// The member of the previous major this member converts from and to.
    pub renames: Option<String>,
    /// Optional explicit member numeric value.
    pub value: Option<u32>,
    pub(crate) span: Span,
}

impl Member {
    /// The numeric value of each of `members`: its explicit value, else its position.
    pub fn resolve_values(members: &[Self]) -> impl Iterator<Item = (u32, &Self)> {
        (0..)
            .zip(members)
            .map(|(position, member)| (member.value.unwrap_or(position), member))
    }
}

/// Built-in or declared type reference.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TypeRef {
    Bool,
    /// Unicode character.
    Char,
    /// UTF-8 string with length and pattern constraints.
    String(StringRequirementContainer),
    /// Byte sequence with length requirement.
    Bytes(Length),
    /// Numeric encoding with optional bounds.
    Number(NumberKind, Range),
    /// Sequence with item type and length requirement.
    List(Box<TypeRef>, Length),
    /// Map from `string` or enumeration keys to values, with entry-count requirement.
    Record {
        key: Box<TypeRef>,
        value: Box<TypeRef>,
        length: Length,
    },
    /// Nullable value.
    Nullable(Box<TypeRef>),
    /// Named declared-type reference.
    Declared(String),
}

impl TypeRef {
    #[must_use]
    pub fn non_null(&self) -> &Self {
        match self {
            Self::Nullable(inner) => inner,
            _ => self,
        }
    }

    #[must_use]
    pub fn is_nullable(&self) -> bool {
        matches!(self, Self::Nullable(_))
    }

    #[must_use]
    pub fn is_same_type(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Bool, Self::Bool)
            | (Self::Char, Self::Char)
            | (Self::String(_), Self::String(_))
            | (Self::Bytes(_), Self::Bytes(_)) => true,
            (Self::Number(kind, _), Self::Number(other, _)) => kind == other,
            (Self::List(item, _), Self::List(other, _))
            | (Self::Nullable(item), Self::Nullable(other)) => item.is_same_type(other),
            (
                Self::Record { key, value, .. },
                Self::Record {
                    key: other_key,
                    value: other_value,
                    ..
                },
            ) => key.is_same_type(other_key) && value.is_same_type(other_value),
            (Self::Declared(name), Self::Declared(other)) => name == other,
            _ => false,
        }
    }

    #[must_use]
    pub fn has_requirements(&self) -> bool {
        match self {
            Self::Bool | Self::Char | Self::Declared(_) => false,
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

    /// The keyword `record<V>` abbreviates: a record with `string` keys of any length.
    #[must_use]
    pub fn is_any_string(&self) -> bool {
        matches!(self, Self::String(requirements) if requirements.is_any())
    }
}

/// Definition-file numeric types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NumberKind {
    U8,
    U16,
    U32,
    U64,
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
    /// Fixed-width unsigned 32-bit integer.
    Fixed32,
    /// Fixed-width unsigned 64-bit integer.
    Fixed64,
}

impl NumberKind {
    /// Returns numeric kinds in declaration order.
    pub const ALL: [Self; 12] = [
        Self::U8,
        Self::U16,
        Self::U32,
        Self::U64,
        Self::I8,
        Self::I16,
        Self::I32,
        Self::I64,
        Self::F32,
        Self::F64,
        Self::Fixed32,
        Self::Fixed64,
    ];

    #[must_use]
    pub fn keyword(self) -> &'static str {
        match self {
            Self::U8 => "u8",
            Self::U16 => "u16",
            Self::U32 => "u32",
            Self::U64 => "u64",
            Self::I8 => "i8",
            Self::I16 => "i16",
            Self::I32 => "i32",
            Self::I64 => "i64",
            Self::F32 => "f32",
            Self::F64 => "f64",
            Self::Fixed32 => "fixed32",
            Self::Fixed64 => "fixed64",
        }
    }

    #[must_use]
    pub fn from_keyword(keyword: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.keyword() == keyword)
    }

    #[must_use]
    pub fn is_64_bit_integer(self) -> bool {
        matches!(self, Self::U64 | Self::I64 | Self::Fixed64)
    }

    #[must_use]
    pub fn is_float(self) -> bool {
        matches!(self, Self::F32 | Self::F64)
    }
}
