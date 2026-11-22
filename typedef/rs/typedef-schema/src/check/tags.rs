use std::collections::HashSet;

use super::{NameCase, SchemaCheck};
use crate::error::DefinitionError;
use crate::model::{Field, Payload, TagList, TagPlace, TypeKind};

impl SchemaCheck<'_> {
    pub(super) fn verify_tags(&self) -> Result<(), DefinitionError> {
        let mut names = HashSet::new();

        for declaration in &self.schema.tags {
            let name = &declaration.name;

            if !NameCase::Snake.matches(name) {
                return Err(DefinitionError::new(
                    declaration.span,
                    format!("the tag name `{name}` must be snake_case"),
                ));
            }

            if !names.insert(name.as_str()) {
                return Err(DefinitionError::new(
                    declaration.span,
                    format!("the tag `{name}` is declared twice"),
                ));
            }

            if let Some(ty) = &declaration.ty
                && !Self::accepts_literals(self.schema, ty)
            {
                return Err(DefinitionError::new(
                    declaration.span,
                    format!(
                        "the tag `{name}` has type {}, but tag values must be booleans, characters, strings, numbers or enumeration members",
                        ty.keyword()
                    ),
                ));
            }
        }

        for declaration in &self.schema.types {
            match &declaration.kind {
                TypeKind::Struct { fields, .. } => {
                    self.verify_tags_of(&declaration.tags, TagPlace::Struct)?;
                    self.verify_field_tags(fields)?;
                }
                TypeKind::Union(variants) => {
                    self.verify_tags_of(&declaration.tags, TagPlace::Union)?;
                    for variant in variants {
                        self.verify_tags_of(&variant.tags, TagPlace::Variant)?;
                        if let Payload::Fields(fields) = &variant.payload {
                            self.verify_field_tags(fields)?;
                        }
                    }
                }
                TypeKind::Enumeration(members) => {
                    self.verify_tags_of(&declaration.tags, TagPlace::Enumeration)?;
                    for member in members {
                        self.verify_tags_of(&member.tags, TagPlace::Member)?;
                    }
                }
            }
        }

        Ok(())
    }

    /// Checks the tags of `fields` and of the fields of a language built on the schema language.
    ///
    /// # Errors
    ///
    /// Returns an error for a tag that isn't declared, permitted on a field, or of its declared value type.
    pub fn verify_field_tags(&self, fields: &[Field]) -> Result<(), DefinitionError> {
        for field in fields {
            self.verify_tags_of(&field.tags, TagPlace::Field)?;
        }

        Ok(())
    }

    /// Validates that each tag is declared, permitted at `place`, has its declared value type, and occurs only once
    /// unless declared `repeated`.
    ///
    /// # Errors
    ///
    /// Returns an error for the first tag that isn't.
    pub fn verify_tags_of(&self, tags: &TagList, place: TagPlace) -> Result<(), DefinitionError> {
        let mut tag_names = HashSet::new();

        for tag in tags.all() {
            let name = &tag.name;
            let Some(declaration) = self.schema.find_tag_declaration(name) else {
                return Err(DefinitionError::new(
                    tag.span,
                    format!(
                        "the tag `{name}` isn't declared; declare it as `tag {name}: Type on {};`",
                        place.keyword()
                    ),
                ));
            };

            if !declaration.places.contains(&place) {
                let places: Vec<String> = declaration
                    .places
                    .iter()
                    .map(|place| format!("`{}`", place.keyword()))
                    .collect();

                return Err(DefinitionError::new(
                    tag.span,
                    format!(
                        "the tag `{name}` can't be used on a `{}`; it is declared for {}",
                        place.keyword(),
                        places.join(", ")
                    ),
                ));
            }

            if !declaration.repeatable && !tag_names.insert(name.as_str()) {
                return Err(DefinitionError::new(
                    tag.span,
                    format!(
                        "the tag `{name}` is used twice on one item; declare it `repeated` to allow that"
                    ),
                ));
            }

            match (&declaration.ty, &tag.value) {
                (None, None) => {}
                (None, Some(_)) => {
                    return Err(DefinitionError::new(
                        tag.span,
                        format!("the tag `{name}` is a flag and accepts no value"),
                    ));
                }
                (Some(ty), None) => {
                    return Err(DefinitionError::new(
                        tag.span,
                        format!("the tag `{name}` requires a value of type {}", ty.keyword()),
                    ));
                }
                (Some(ty), Some(value)) => {
                    self.schema.resolve_value(value, ty).map_err(|error| {
                        DefinitionError::new(
                            tag.span,
                            format!("invalid value for the tag `{name}`: {error}"),
                        )
                    })?;
                }
            }
        }

        Ok(())
    }
}
