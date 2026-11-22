use typedef_schema::{OverlayChange, TypeDeclaration};

use super::CsDeclarationBuilder;
use crate::declarations::property::{CsProperty, PropertyForm};
use crate::syntax::code::CsCode;
use crate::syntax::text::{CsText, CsType};

const ORIGINAL: &str = "original";

impl<'s> CsDeclarationBuilder<'_, 's> {
    /// `Apply(original)` of `overlay`, the overlay of `original`: a copy of `original` with the overlay's changes.
    pub(super) fn write_overlay_apply(
        &self,
        code: &mut CsCode,
        overlay: &'s TypeDeclaration,
        original: &'s TypeDeclaration,
    ) {
        let class = original.name.to_pascal_name();
        let changes = self.create_struct_properties(overlay);
        let values: Vec<String> = self
            .create_struct_properties(original)
            .iter()
            .zip(&changes)
            .map(|(original, overlay)| self.format_overlay_value(original, overlay))
            .collect();

        code.write_line("");
        code.write_docs(&[format!(
            "`{ORIGINAL}` with the changes of the `{}`.",
            overlay.name
        )]);
        code.write_block(
            format!("public {class} Apply({class} {ORIGINAL})"),
            |code| {
                Self::write_arguments(code, &format!("return new {class}("), values);
            },
        );
    }

    /// The value of the property `original` after the change `overlay`: the original's when the overlay has none.
    fn format_overlay_value(&self, original: &CsProperty<'_>, overlay: &CsProperty<'_>) -> String {
        let (original_value, overlay_value) =
            (format!("{ORIGINAL}.{}", original.name), &overlay.name);
        let (absent, present) = match overlay.form() {
            PropertyForm::Both => (
                format!("!{overlay_value}.HasValue"),
                format!("{overlay_value}.Value"),
            ),
            _ if overlay.inner().is_value_type() => (
                format!("{overlay_value} is null"),
                format!("{overlay_value}.Value"),
            ),
            _ => (format!("{overlay_value} is null"), overlay_value.clone()),
        };
        let value = match self.schema.resolve_overlay_change(original.field) {
            OverlayChange::Replace if original.form() == PropertyForm::Both => {
                overlay_value.clone()
            }
            OverlayChange::Replace => present,
            OverlayChange::MergeEntries => {
                format!(
                    "global::Typedef.Core.Overlays.RecordMerge.Apply({original_value}, {present})"
                )
            }
            OverlayChange::Apply(structure) => {
                let base = match original.form() {
                    PropertyForm::Always => original_value.clone(),
                    _ => format!(
                        "{original_value} ?? new {}()",
                        structure.name.to_pascal_name()
                    ),
                };
                let application = format!("{present}.Apply({base})");

                if original.field.ty.is_nullable() {
                    format!("{present} is null ? null : {application}")
                } else {
                    application
                }
            }
        };

        format!("{absent} ? {original_value} : {value}")
    }
}
