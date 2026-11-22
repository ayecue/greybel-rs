mod declarations;
mod fields;
mod names;
mod overlays;
mod renames;
mod requirements;
mod self_containment;
mod tags;
mod types;
mod values;

use std::collections::HashMap;

pub use names::{NameCase, NameTable, ReservedName};

use crate::error::DefinitionError;
use crate::model::{Schema, TypeDeclaration};

/// Checks a schema: its names, constants, tags, declarations, and that no type contains itself. A language built on
/// the schema language checks its own items with the methods for types, fields and tags.
pub struct SchemaCheck<'a> {
    schema: &'a Schema,
    types: HashMap<&'a str, &'a TypeDeclaration>,
}

impl<'a> SchemaCheck<'a> {
    #[must_use]
    pub fn of(schema: &'a Schema) -> Self {
        Self {
            schema,
            types: schema
                .types
                .iter()
                .map(|declaration| (declaration.name.as_str(), declaration))
                .collect(),
        }
    }

    /// Checks a `.schema` file.
    ///
    /// # Errors
    ///
    /// Returns the first error found.
    pub fn verify(&self) -> Result<(), DefinitionError> {
        self.verify_with(&mut NameTable::default())
    }

    /// Checks the schema with `names`, the namespace a language built on it declares its own names in too.
    ///
    /// # Errors
    ///
    /// Returns the first error found.
    pub fn verify_with(&self, names: &mut NameTable) -> Result<(), DefinitionError> {
        self.verify_names(names)?;
        self.verify_constants()?;
        self.verify_tags()?;
        Self::verify_renames(&self.schema.types, NameCase::Pascal)?;
        for declaration in &self.schema.types {
            self.verify_parent(declaration)?;
        }

        for declaration in &self.schema.types {
            self.verify_declaration(declaration)?;
        }

        for declaration in &self.schema.types {
            self.verify_self_containment(declaration, &mut Vec::new())?;
        }

        self.verify_overlays()
    }
}
