use super::Span;
use crate::versions::Version;

/// `use name M.m;` or `use name M.m as alias;`: the types, constants and tags of version `M.m` of schema `name`,
/// declared under their own names, or as `alias.Name` with an alias.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    pub name: String,
    pub version: Version,
    pub alias: Option<String>,
    pub(crate) span: Span,
}

/// The schema version that declares an imported type or constant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeOrigin {
    pub schema: String,
    pub version: Version,
}

impl Import {
    /// The name an imported item `name` is declared under.
    #[must_use]
    pub fn qualify(&self, name: &str) -> String {
        match &self.alias {
            Some(alias) => format!("{alias}.{name}"),
            None => name.to_owned(),
        }
    }

    /// The name an imported item has in its own schema: `Limit` of `l.Limit`; other names unchanged.
    #[must_use]
    pub fn strip_alias(name: &str) -> &str {
        name.rsplit_once('.').map_or(name, |(_, local)| local)
    }

    #[must_use]
    pub fn origin(&self) -> TypeOrigin {
        TypeOrigin {
            schema: self.name.clone(),
            version: self.version,
        }
    }
}
