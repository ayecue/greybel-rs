use typedef_schema::{DefinitionError, Schema, SchemaLibrary, Span, Version};

use super::{Protocol, Status};
use crate::constraints::ConstraintTable;
use crate::fingerprint::Fingerprint;
use crate::syntax::DefinitionParser;
use crate::versions::ProtocolAdditionTable;

/// Parsed, validated duplex definition: its protocol and the schema of its types.
#[derive(Debug, Clone, PartialEq)]
pub struct Definition {
    pub(crate) core: Option<CoreUse>,
    pub(crate) status: Status,
    pub(crate) protocol: Option<Protocol>,
    pub(crate) schema: Schema,
}

/// Declared duplex-core dependency.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoreUse {
    /// Required core version.
    pub version: Version,
    pub(crate) span: Span,
}

impl Definition {
    /// Parses and validates definition source without imports.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid syntax or semantics, or for an import.
    pub fn parse(source: &str) -> Result<Self, DefinitionError> {
        Self::parse_in(source, &mut SchemaLibrary::default())
    }

    /// Parses and validates definition source, with its imports from `library`.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid syntax or semantics, or an import that can't be resolved.
    pub fn parse_in(source: &str, library: &mut SchemaLibrary) -> Result<Self, DefinitionError> {
        let definition = DefinitionParser::new(source)?.parse(library)?;

        ConstraintTable::of(&definition).verify()?;

        Ok(definition)
    }

    #[must_use]
    pub fn core(&self) -> Option<Version> {
        self.core.map(|core| core.version)
    }

    #[must_use]
    pub fn status(&self) -> &Status {
        &self.status
    }

    #[must_use]
    pub fn protocol(&self) -> Option<&Protocol> {
        self.protocol.as_ref()
    }

    /// The definition's types, constants and tag declarations.
    #[must_use]
    pub fn schema(&self) -> &Schema {
        &self.schema
    }

    /// Whether the definition declares types or constants of an imported schema, as `use name M.m;` does.
    #[must_use]
    pub fn has_imported_types(&self) -> bool {
        self.schema
            .types()
            .iter()
            .any(|declaration| declaration.origin.is_some())
            || self
                .schema
                .constants()
                .iter()
                .any(|constant| constant.origin.is_some())
    }

    #[must_use]
    pub fn fingerprint(&self) -> u32 {
        Fingerprint::of(self, &ProtocolAdditionTable::default())
    }
}
