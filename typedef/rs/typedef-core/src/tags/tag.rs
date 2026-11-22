/// Metadata tag on a definition item.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tag {
    pub name: &'static str,
    pub value: TagValue,
}

/// Tag value with its declared type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TagValue {
    /// Tag with no declared value type.
    Flag,
    Bool(bool),
    Integer(i128),
    Float(f64),
    Text(&'static str),
    Char(char),
    Member {
        name: &'static str,
        value: u32,
    },
}

impl Tag {
    /// Returns the first tag named `name` in `tags`.
    #[must_use]
    pub fn find<'t>(tags: &'t [Self], name: &str) -> Option<&'t Self> {
        tags.iter().find(|tag| tag.name == name)
    }

    /// Returns every tag named `name` in `tags`.
    ///
    /// Only `repeated` tags can have multiple matches.
    pub fn find_all<'t>(tags: &'t [Self], name: &'t str) -> impl Iterator<Item = &'t Self> {
        tags.iter().filter(move |tag| tag.name == name)
    }

    #[must_use]
    pub fn text(&self) -> Option<&'static str> {
        match self.value {
            TagValue::Text(text) => Some(text),
            _ => None,
        }
    }

    #[must_use]
    pub fn integer(&self) -> Option<i128> {
        match self.value {
            TagValue::Integer(integer) => Some(integer),
            _ => None,
        }
    }
}
