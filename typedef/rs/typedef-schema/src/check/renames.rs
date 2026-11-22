use std::collections::HashMap;

use super::{NameCase, SchemaCheck};
use crate::error::DefinitionError;
use crate::model::Renamable;

impl SchemaCheck<'_> {
    /// Checks the `renames` of other `items`: each names another item, written in `case`, that no other declares
    /// or renames too, so each item of the previous major converts to at most one of them.
    ///
    /// # Errors
    ///
    /// Returns the first invalid `renames`.
    pub fn verify_renames<T: Renamable>(
        items: &[T],
        case: NameCase,
    ) -> Result<(), DefinitionError> {
        let mut targets = HashMap::new();

        for item in items {
            let Some(renames) = item.renames() else {
                continue;
            };

            if renames == item.name() {
                return Err(DefinitionError::new(
                    item.span(),
                    format!("`{renames}` renames itself; remove `renames {renames}`"),
                ));
            }

            if !case.matches(renames) {
                return Err(DefinitionError::new(
                    item.span(),
                    format!(
                        "the name `{renames}` that `{}` renames must be {case}",
                        item.name()
                    ),
                ));
            }

            if let Some(previous) = targets.insert(renames, item.name()) {
                return Err(DefinitionError::new(
                    item.span(),
                    format!("`{previous}` and `{}` both rename `{renames}`", item.name()),
                ));
            }

            if items.iter().any(|other| other.name() == renames) {
                return Err(DefinitionError::new(
                    item.span(),
                    format!(
                        "`{}` renames `{renames}`, which is declared here too, so the previous major's `{renames}` would convert to both; rename the other `{renames}`",
                        item.name()
                    ),
                ));
            }
        }

        Ok(())
    }
}
