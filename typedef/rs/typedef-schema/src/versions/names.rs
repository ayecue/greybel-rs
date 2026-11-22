use std::fmt::{self, Write};

use super::TypeFingerprint;
use crate::model::{Field, Payload, Schema, TypeKind};

/// The names of a version's types, fields, variants and members in declaration order, hashed into the fingerprint that
/// detects a renamed item in a released version. The layout fingerprint excludes names; the JSON codec doesn't.
#[derive(Default)]
pub struct NameFingerprint {
    text: String,
}

impl NameFingerprint {
    #[must_use]
    pub fn of_schema(schema: &Schema) -> u32 {
        let mut fingerprint = Self::default();
        let _ = fingerprint.write_schema(schema);

        fingerprint.into_hash()
    }

    #[must_use]
    pub fn into_hash(self) -> u32 {
        TypeFingerprint::hash_fnv1a(self.text.as_bytes())
    }

    pub fn write_schema(&mut self, schema: &Schema) -> fmt::Result {
        for declaration in schema.types() {
            write!(self.text, "{}", declaration.name)?;
            self.write_renames(declaration.renames.as_deref())?;
            match &declaration.kind {
                TypeKind::Struct { fields, .. } => self.write_fields(fields)?,
                TypeKind::Union(variants) => {
                    for variant in variants {
                        write!(self.text, "|{}", variant.name)?;
                        self.write_renames(variant.renames.as_deref())?;
                        if let Payload::Fields(fields) = &variant.payload {
                            self.write_fields(fields)?;
                        }
                    }
                }
                TypeKind::Enumeration(members) => {
                    for member in members {
                        write!(self.text, "|{}", member.name)?;
                        self.write_renames(member.renames.as_deref())?;
                    }
                }
            }

            writeln!(self.text)?;
        }

        Ok(())
    }

    pub fn write_fields(&mut self, fields: &[Field]) -> fmt::Result {
        write!(self.text, "{{")?;
        for field in fields {
            write!(self.text, "{}", field.name)?;
            self.write_renames(field.renames.as_deref())?;
            write!(self.text, ",")?;
        }

        write!(self.text, "}}")
    }
}

impl NameFingerprint {
    /// Writes `<old` for an item that renames `old`, and nothing otherwise, so the names of released items without
    /// one retain their hash.
    fn write_renames(&mut self, renames: Option<&str>) -> fmt::Result {
        match renames {
            Some(renames) => write!(self.text, "<{renames}"),
            None => Ok(()),
        }
    }
}

impl Write for NameFingerprint {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.text.write_str(text)
    }
}
