use std::collections::HashSet;
use std::fmt::{self, Display, Formatter};

use super::SchemaCheck;
use crate::error::DefinitionError;
use crate::model::Span;

/// The way a declared name is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameCase {
    /// `PascalCase`: types, members, variants.
    Pascal,
    /// `snake_case`: fields, tags.
    Snake,
    /// `CAPITALIZED_SNAKE_CASE`: constants.
    CapitalizedSnake,
}

impl Display for NameCase {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Pascal => "PascalCase",
            Self::Snake => "snake_case",
            Self::CapitalizedSnake => "CAPITALIZED_SNAKE_CASE",
        })
    }
}

impl NameCase {
    /// Whether `name`, without the alias of its import, is written in this case.
    #[must_use]
    pub fn matches(self, name: &str) -> bool {
        let name = name.rsplit_once('.').map_or(name, |(_, name)| name);

        match self {
            Self::Pascal => {
                name.starts_with(|char: char| char.is_ascii_uppercase())
                    && name.chars().all(|char| char.is_ascii_alphanumeric())
            }
            Self::Snake => {
                name.starts_with(|char: char| char.is_ascii_lowercase())
                    && name.chars().all(|char| {
                        char.is_ascii_lowercase() || char.is_ascii_digit() || char == '_'
                    })
            }
            Self::CapitalizedSnake => {
                name.starts_with(|char: char| char.is_ascii_uppercase())
                    && name.chars().all(|char| {
                        char.is_ascii_uppercase() || char.is_ascii_digit() || char == '_'
                    })
            }
        }
    }
}

/// A name a language built on the schema language reserves, such as duplex's `Result`.
#[derive(Debug, Clone, Copy)]
pub struct ReservedName {
    pub name: &'static str,
    /// What the name is, as in `a keyword of responses`.
    pub role: &'static str,
}

/// The names declared in one namespace: a schema's types, and the names a language built on it declares there.
#[derive(Debug, Default)]
pub struct NameTable {
    names: HashSet<String>,
    reserved: &'static [ReservedName],
}

impl NameTable {
    #[must_use]
    pub fn with_reserved(reserved: &'static [ReservedName]) -> Self {
        Self {
            names: HashSet::new(),
            reserved,
        }
    }

    /// Declares `name`, a name in `PascalCase` that isn't reserved or declared yet.
    ///
    /// # Errors
    ///
    /// Returns an error for a name that is in another case, reserved or declared.
    pub fn declare(&mut self, name: &str, span: Span) -> Result<(), DefinitionError> {
        if !NameCase::Pascal.matches(name) {
            return Err(DefinitionError::new(
                span,
                format!("the name `{name}` must be PascalCase"),
            ));
        }

        if let Some(reserved) = self.reserved.iter().find(|reserved| reserved.name == name) {
            return Err(DefinitionError::new(
                span,
                format!("the name `{name}` is reserved as {}", reserved.role),
            ));
        }

        if !self.names.insert(name.to_owned()) {
            return Err(DefinitionError::new(
                span,
                format!("`{name}` is declared twice"),
            ));
        }

        Ok(())
    }
}

impl SchemaCheck<'_> {
    pub(super) fn verify_names(&self, names: &mut NameTable) -> Result<(), DefinitionError> {
        for declaration in &self.schema.types {
            names.declare(&declaration.name, declaration.span)?;
        }

        Ok(())
    }

    pub(super) fn verify_member_name<'n>(
        names: &mut HashSet<&'n str>,
        name: &'n str,
        span: Span,
    ) -> Result<(), DefinitionError> {
        if !NameCase::Pascal.matches(name) {
            return Err(DefinitionError::new(
                span,
                format!("the name `{name}` must be PascalCase"),
            ));
        }

        if !names.insert(name) {
            return Err(DefinitionError::new(
                span,
                format!("`{name}` is declared twice"),
            ));
        }

        Ok(())
    }
}
