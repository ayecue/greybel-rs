use super::SchemaCheck;
use crate::error::DefinitionError;
use crate::model::{Span, TypeKind, TypeRef};

impl SchemaCheck<'_> {
    /// Checks that `ty` names declared types and has valid requirements.
    ///
    /// # Errors
    ///
    /// Returns an error for an undeclared type or an invalid requirement.
    pub fn verify_type(&self, ty: &TypeRef, span: Span) -> Result<(), DefinitionError> {
        Self::verify_requirements(ty, span)?;

        match ty {
            TypeRef::Bool
            | TypeRef::Char
            | TypeRef::String(_)
            | TypeRef::Bytes(_)
            | TypeRef::Number(..) => Ok(()),
            TypeRef::List(item, _) => self.verify_type(item, span),
            TypeRef::Record { key, value, .. } => {
                self.verify_record_key(key, span)?;

                self.verify_type(value, span)
            }
            TypeRef::Nullable(inner) => self.verify_type(inner, span),
            TypeRef::Declared(name) if self.types.contains_key(name.as_str()) => Ok(()),
            TypeRef::Declared(name) => Err(DefinitionError::new(
                span,
                format!("no type `{name}` is declared"),
            )),
        }
    }

    fn verify_record_key(&self, key: &TypeRef, span: Span) -> Result<(), DefinitionError> {
        let is_enumeration = |name: &str| {
            matches!(
                self.types.get(name).map(|declaration| &declaration.kind),
                Some(TypeKind::Enumeration(_))
            )
        };

        match key {
            TypeRef::String(_) => self.verify_type(key, span),
            TypeRef::Declared(name) if is_enumeration(name) => Ok(()),
            TypeRef::Declared(name) if !self.types.contains_key(name.as_str()) => {
                self.verify_type(key, span)
            }
            _ => Err(DefinitionError::new(
                span,
                format!(
                    "the keys of a record must be `string` or an enumeration, not {}",
                    key.keyword()
                ),
            )),
        }
    }
}
