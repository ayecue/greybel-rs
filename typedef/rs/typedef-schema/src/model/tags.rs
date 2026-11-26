use super::{DocumentationRef, Literal, Span, StringRequirementContainer, TypeRef};

/// The tag of a field whose struct contains only the settings it changes, or of a struct that has an overlay:
/// `use typedef 1.0;` declares it.
pub const OVERLAY_TAG: &str = "overlay";

/// The tag of an enumeration or union whose members or variants are written in kebab-case: `use typedef 1.0;` declares
/// it.
pub const KEBAB_CASE_TAG: &str = "kebab_case";
pub const LOWER_CASE_TAG: &str = "lower_case";

/// The tag of a field whose JSON key is the tag's text instead of the field's name in camelCase, such as `$schema`, or
/// of a member or variant written as the tag's text, such as `In-Game`:
/// `use typedef 1.0;` declares it.
pub const JSON_NAME_TAG: &str = "json_name";

/// Generator metadata declaration. Tags do not affect binary layout, fingerprints, or migrations.
#[derive(Debug, Clone, PartialEq)]
pub struct TagDeclaration {
    pub docs: DocumentationRef,
    pub name: String,
    /// Value type, or `None` for a flag.
    pub ty: Option<TypeRef>,
    /// Definition elements that accept this tag.
    pub places: Vec<TagPlace>,
    /// Whether one item can repeat this tag.
    pub repeatable: bool,
    pub(crate) span: Span,
}

/// Definition element that accepts a tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TagPlace {
    /// Struct, union variant, or field of a language built on the schema language, such as a message's.
    Field,
    Struct,
    Union,
    Variant,
    Enumeration,
    Member,
    /// Element of a language built on the schema language.
    Extension(ExtensionPlace),
}

/// Element of a language built on the schema language that accepts tags, such as duplex's `protocol`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExtensionPlace(pub &'static str);

impl TagPlace {
    /// The places of the schema language itself.
    pub const SCHEMA: [Self; 6] = [
        Self::Field,
        Self::Struct,
        Self::Union,
        Self::Variant,
        Self::Enumeration,
        Self::Member,
    ];

    #[must_use]
    pub fn keyword(self) -> &'static str {
        match self {
            Self::Field => "field",
            Self::Struct => "struct",
            Self::Union => "union",
            Self::Variant => "variant",
            Self::Enumeration => "enum",
            Self::Member => "member",
            Self::Extension(ExtensionPlace(keyword)) => keyword,
        }
    }
}

/// Item tag annotation: `@name` or `@name(value)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    pub name: String,
    pub value: Option<Literal>,
    pub(crate) span: Span,
}

/// Declaration-ordered tag annotations.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TagList(Vec<Tag>);

impl TagList {
    pub(crate) fn push(&mut self, tag: Tag) {
        self.0.push(tag);
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    #[must_use]
    pub fn all(&self) -> &[Tag] {
        &self.0
    }

    /// Returns tags named `name`. Only `repeated` declarations permit multiple matches.
    pub fn find_all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Tag> {
        self.0.iter().filter(move |tag| tag.name == name)
    }

    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.find_all(name).next().is_some()
    }
}

impl TagDeclaration {
    /// The generator tags `use typedef 1.0;` declares at `span`.
    pub(crate) fn create_typedef_tags(span: Span) -> [Self; 4] {
        [Self {
            docs: DocumentationRef::from_lines(vec![
                "On a field: the field contains only the settings it changes, the overlay of its struct. On a struct: the struct has an overlay."
                    .to_owned(),
            ]),
            name: OVERLAY_TAG.to_owned(),
            ty: None,
            places: vec![TagPlace::Field, TagPlace::Struct],
            repeatable: false,
            span,
        },
        Self {
            docs: DocumentationRef::from_lines(vec![
                "The members or variants are written in kebab-case, such as `number-literals` for `NumberLiterals`."
                    .to_owned(),
            ]),
            name: KEBAB_CASE_TAG.to_owned(),
            ty: None,
            places: vec![TagPlace::Enumeration, TagPlace::Union],
            repeatable: false,
            span,
        },
        Self {
            docs: DocumentationRef::from_lines(vec![
                "The members or variants are written in lowercase, such as `greyscript` for `GreyScript`.".to_owned(),
            ]),
            name: LOWER_CASE_TAG.to_owned(),
            ty: None,
            places: vec![TagPlace::Enumeration, TagPlace::Union],
            repeatable: false,
            span,
        },
        Self {
            docs: DocumentationRef::from_lines(vec![
                "The JSON key of a field, such as `$schema`, instead of its name in camelCase; the JSON text of a member or variant, such as `In-Game`, instead of its name.".to_owned(),
            ]),
            name: JSON_NAME_TAG.to_owned(),
            ty: Some(TypeRef::String(StringRequirementContainer::default())),
            places: vec![TagPlace::Field, TagPlace::Member, TagPlace::Variant],
            repeatable: false,
            span,
        }]
    }
}
