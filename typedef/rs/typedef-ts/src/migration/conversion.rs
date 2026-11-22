use oxc_ast::ast::{BinaryOperator, Expression};
use typedef_schema::{Direction, Field, TypeMigration, TypeShape};

use super::{ARRAY, ENTRY, ITEM, MAP, OBJECT, TsMigrationBuilder};
use crate::type_mapper::names::TsName;

impl<'a> TsMigrationBuilder<'_, 'a> {
    /// The expression converting the value `value` reads, of `from` in the source major, to `to` in the target
    /// major. Converting a declared type calls its method on `this`.
    #[must_use]
    pub fn convert(
        &self,
        direction: Direction,
        from: &TypeShape<'_>,
        to: &TypeShape<'_>,
        value: &dyn Fn() -> Expression<'a>,
    ) -> Expression<'a> {
        let ts = self.ts;

        if !Self::contains_declared(from) {
            return value();
        }

        match (from, to) {
            (TypeShape::List(from, _), TypeShape::List(to, _)) => ts.create_method_call(
                value(),
                "map",
                vec![ts.create_arrow(
                    ITEM,
                    self.convert(direction, from, to, &|| ts.create_id(ITEM)),
                )],
            ),
            (
                TypeShape::Record {
                    key: from_key,
                    value: from,
                    ..
                },
                TypeShape::Record {
                    key: to_key,
                    value: to,
                    ..
                },
            ) => {
                let entry = |index: u32| {
                    ts.create_index(ts.create_id(ENTRY), ts.create_number_literal(index))
                };
                let entry_array = ts.create_array_literal(vec![
                    self.convert(direction, from_key, to_key, &|| entry(0)),
                    self.convert(direction, from, to, &|| entry(1)),
                ]);

                if matches!(**from_key, TypeShape::String(_)) {
                    return ts.create_method_call(
                        ts.create_id(OBJECT),
                        "fromEntries",
                        vec![ts.create_method_call(
                            ts.create_method_call(ts.create_id(OBJECT), "entries", vec![value()]),
                            "map",
                            vec![ts.create_arrow(ENTRY, entry_array)],
                        )],
                    );
                }

                ts.create_new(
                    ts.create_id(MAP),
                    vec![ts.create_method_call(
                        ts.create_method_call(ts.create_id(ARRAY), "from", vec![value()]),
                        "map",
                        vec![ts.create_arrow(ENTRY, entry_array)],
                    )],
                )
            }
            (TypeShape::Nullable(from), TypeShape::Nullable(to)) => ts.create_conditional(
                ts.create_binary(
                    value(),
                    BinaryOperator::StrictEquality,
                    ts.create_null_literal(),
                ),
                ts.create_null_literal(),
                self.convert(direction, from, to, value),
            ),
            (from, to) => {
                let ((Direction::Up, _, Some(newer)) | (Direction::Down, Some(newer), _)) =
                    (direction, from.declared_name(), to.declared_name())
                else {
                    unreachable!("a convertible declared type converts to a declared type");
                };

                ts.create_method_call(
                    ts.create_this(),
                    &Self::to_method_name(direction, newer),
                    vec![value()],
                )
            }
        }
    }

    /// The properties of the target class converted from the source fields `from` of `source`: each field paired with
    /// a source field converts it; the target class's constructor defaults the others.
    #[must_use]
    pub fn convert_properties(
        &self,
        direction: Direction,
        from: &[&Field],
        to: &[&Field],
        source: &str,
    ) -> Vec<(String, Expression<'a>)> {
        let ts = self.ts;
        let (source_schema, target_schema) = (
            self.migration.resolve_source(direction),
            self.migration.resolve_target(direction),
        );

        TypeMigration::pair_fields(direction, from, to)
            .pairs
            .into_iter()
            .map(|(from, to)| {
                let path = format!("{source}.{}", from.name.to_property_name());
                let access = || ts.create_path(&path);
                let (from_shape, to_shape) = (
                    source_schema.resolve_shape(&from.ty),
                    target_schema.resolve_shape(&to.ty),
                );
                let value = if from.optional && Self::contains_declared(&from_shape) {
                    ts.create_conditional(
                        ts.create_binary(
                            access(),
                            BinaryOperator::StrictEquality,
                            ts.create_undefined_literal(),
                        ),
                        ts.create_undefined_literal(),
                        self.convert(direction, &from_shape, &to_shape, &access),
                    )
                } else {
                    self.convert(direction, &from_shape, &to_shape, &access)
                };

                (to.name.to_property_name(), value)
            })
            .collect()
    }

    /// `new class(properties)`, or `new class()` for a class without properties, whose constructor takes no body.
    #[must_use]
    pub fn construct(
        &self,
        class: &str,
        has_properties: bool,
        properties: Vec<(String, Expression<'a>)>,
    ) -> Expression<'a> {
        let ts = self.ts;

        if !has_properties {
            return ts.create_new(ts.create_path(class), Vec::new());
        }

        let (names, values): (Vec<String>, Vec<Expression<'a>>) = properties.into_iter().unzip();
        let properties = names.iter().map(String::as_str).zip(values).collect();

        ts.create_new(ts.create_path(class), vec![ts.create_object(properties)])
    }

    /// Whether values of `shape` contain values of a declared type, which convert by their own method.
    fn contains_declared(shape: &TypeShape<'_>) -> bool {
        match shape {
            TypeShape::List(item, _) | TypeShape::Nullable(item) => Self::contains_declared(item),
            TypeShape::Record { key, value, .. } => {
                Self::contains_declared(key) || Self::contains_declared(value)
            }
            TypeShape::Struct(_) | TypeShape::Union(_) | TypeShape::Enumeration(_) => true,
            _ => false,
        }
    }
}
