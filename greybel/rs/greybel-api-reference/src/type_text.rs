use meta_utils::{ArgumentDefault, BaseType, TypeMeta, Variation};

use crate::protocol::{Literal, TypePart, TypeText};

impl TypeText {
    /// Converts `type_meta` to display text and separates names from punctuation for links and styles.
    pub(crate) fn of(type_meta: &TypeMeta) -> Self {
        let mut parts = Vec::new();

        Self::write(type_meta, &mut parts);

        Self { parts }
    }

    /// Formats type syntax such as `list<map<string,number>>`.
    #[must_use]
    pub fn to_text(&self) -> String {
        self.parts
            .iter()
            .map(|part| match part {
                TypePart::Text { text } => text.as_str(),
                TypePart::Name { name } => name.as_str(),
            })
            .collect()
    }

    /// Joins union alternatives as `a | b`; an empty type list becomes `null`.
    pub(crate) fn format_union(types: &[Self]) -> String {
        if types.is_empty() {
            return "null".to_owned();
        }

        types
            .iter()
            .map(Self::to_text)
            .collect::<Vec<_>>()
            .join(" | ")
    }

    fn write(type_meta: &TypeMeta, parts: &mut Vec<TypePart>) {
        match type_meta {
            TypeMeta::Name(name) => parts.push(TypePart::Name { name: name.clone() }),
            TypeMeta::List(value) => {
                Self::name(BaseType::List, parts);
                Self::text("<", parts);
                Self::write(value, parts);
                Self::text(">", parts);
            }
            TypeMeta::Map { key, value } => {
                Self::name(BaseType::Map, parts);
                Self::text("<", parts);
                Self::write(key, parts);
                Self::text(",", parts);
                Self::write(value, parts);
                Self::text(">", parts);
            }
        }
    }

    fn name(base: BaseType, parts: &mut Vec<TypePart>) {
        parts.push(TypePart::Name {
            name: base.as_str().to_owned(),
        });
    }

    fn text(text: &str, parts: &mut Vec<TypePart>) {
        parts.push(TypePart::Text {
            text: text.to_owned(),
        });
    }
}

impl Literal {
    /// Formats a GreyScript literal, doubling quotes inside strings.
    #[must_use]
    pub fn to_text(&self) -> String {
        match self {
            Self::String { value } => format!("\"{}\"", value.replace('"', "\"\"")),
            Self::Number { value } => value.to_string(),
        }
    }
}

impl From<&ArgumentDefault> for Literal {
    fn from(default: &ArgumentDefault) -> Self {
        match default {
            ArgumentDefault::String(value) => Self::String {
                value: value.clone(),
            },
            ArgumentDefault::Number(value) => Self::Number { value: *value },
        }
    }
}

impl From<&Variation> for Literal {
    fn from(variation: &Variation) -> Self {
        match variation {
            Variation::Text(value) => Self::String {
                value: value.clone(),
            },
            Variation::Number(value) => Self::Number { value: *value },
        }
    }
}
