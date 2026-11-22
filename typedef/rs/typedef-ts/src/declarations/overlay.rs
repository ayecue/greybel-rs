use oxc_ast::ast::{BinaryOperator, ClassElement, Expression};
use typedef_schema::{Field, OverlayChange, TypeDeclaration, TypeShape};

use super::TsDeclarationBuilder;
use crate::ast::{ModifierContainer, Parameter};
use crate::type_mapper::names::TsName;

const APPLY: &str = "apply";
const ORIGINAL: &str = "original";
const MAP: &str = "Map";

impl<'t, 'a> TsDeclarationBuilder<'_, 't, 'a> {
    /// `apply(original)` of `overlay`, the overlay of `original`: a copy of `original` with the overlay's changes.
    pub(super) fn generate_overlay_apply(
        &self,
        overlay: &TypeDeclaration,
        original: &'t TypeDeclaration,
    ) -> ClassElement<'a> {
        let ts = self.types.ts();
        let class = self.types.map_declared_name(&original.name);
        let fields = self.schema.resolve_struct_properties(original);
        let properties: Vec<String> = fields
            .iter()
            .map(|field| field.name.to_property_name())
            .collect();
        let values = fields
            .iter()
            .zip(&properties)
            .map(|(field, property)| {
                (
                    property.as_str(),
                    self.generate_overlay_value(field, property),
                )
            })
            .collect();

        ts.create_method(
            ts.attach_doc(format!(
                "`{ORIGINAL}` with the changes of the `{}`.",
                overlay.name
            )),
            APPLY,
            vec![Parameter::new(ORIGINAL, ts.create_type(&class, Vec::new()))],
            ts.create_type(&class, Vec::new()),
            vec![ts.create_return(Some(
                ts.create_new(ts.create_id(&class), vec![ts.create_object(values)]),
            ))],
            ModifierContainer::NONE,
        )
    }

    /// The value of `property` of `field` after the change: the original's when the overlay has none.
    fn generate_overlay_value(&self, field: &Field, property: &str) -> Expression<'a> {
        let ts = self.types.ts();
        let overlay = || ts.create_member(ts.create_this(), property);
        let original = || ts.create_member(ts.create_id(ORIGINAL), property);
        let value = match self.schema.resolve_overlay_change(field) {
            OverlayChange::Replace => overlay(),
            OverlayChange::MergeEntries => match self.schema.resolve_shape(&field.ty) {
                TypeShape::Record { key, .. } if !matches!(*key, TypeShape::String(_)) => ts
                    .create_new(
                        ts.create_id(MAP),
                        vec![ts.create_array_spread(vec![original(), overlay()])],
                    ),
                _ => ts.create_object_spread(vec![original(), overlay()]),
            },
            OverlayChange::Apply(structure) => {
                let base = if field.ty.is_nullable() || field.optional {
                    let defaults = if self.schema.resolve_struct_properties(structure).is_empty() {
                        Vec::new()
                    } else {
                        vec![ts.create_object(Vec::new())]
                    };
                    let class = self.types.map_declared_name(&structure.name);

                    ts.create_coalesce(original(), ts.create_new(ts.create_id(&class), defaults))
                } else {
                    original()
                };
                let application = ts.create_method_call(overlay(), APPLY, vec![base]);

                if field.ty.is_nullable() {
                    ts.create_conditional(
                        ts.create_binary(
                            overlay(),
                            BinaryOperator::StrictEquality,
                            ts.create_null_literal(),
                        ),
                        ts.create_null_literal(),
                        application,
                    )
                } else {
                    application
                }
            }
        };

        ts.create_conditional(
            ts.create_binary(
                overlay(),
                BinaryOperator::StrictEquality,
                ts.create_undefined_literal(),
            ),
            original(),
            value,
        )
    }
}
