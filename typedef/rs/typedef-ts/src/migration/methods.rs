use oxc_ast::ast::{BinaryOperator, ClassElement, Statement};
use oxc_span::SPAN;
use typedef_schema::{Member, Payload, TypeConversion, TypeKind, TypeMigration, Variant};

use super::{RANGE_ERROR, TsMigrationBuilder, VALUE};
use crate::ast::{ModifierContainer, Parameter};

impl<'a> TsMigrationBuilder<'_, 'a> {
    /// The methods of `conversions`: those with a body for automatic conversions and abstract ones otherwise.
    #[must_use]
    pub fn generate_methods(&self, conversions: &[TypeConversion<'_>]) -> Vec<ClassElement<'a>> {
        conversions
            .iter()
            .map(|conversion| self.generate_method(conversion))
            .collect()
    }

    /// `export abstract class name` with the conversions in each direction of every type both majors declare.
    #[must_use]
    pub fn generate_class(&self, name: &str) -> Statement<'a> {
        let ts = self.ts;
        let members = [
            typedef_schema::Direction::Up,
            typedef_schema::Direction::Down,
        ]
        .into_iter()
        .flat_map(|direction| {
            self.generate_methods(&self.migration.resolve_all_conversions(direction))
        })
        .collect();

        ts.create_class(SPAN, name, true, None, members)
    }

    fn generate_method(&self, conversion: &TypeConversion<'_>) -> ClassElement<'a> {
        let ts = self.ts;
        let direction = conversion.direction;
        let name = Self::to_method_name(direction, &conversion.newer().name);
        let from_class = self
            .resolve_source_types(direction)
            .map_declared_name(&conversion.from.name);
        let to_class = self
            .resolve_target_types(direction)
            .map_declared_name(&conversion.to.name);
        let parameter = || Parameter::new(VALUE, ts.create_type(&from_class, Vec::new()));

        if !conversion.automatic {
            return ts.create_abstract_method(
                &name,
                vec![parameter()],
                ts.create_type(&to_class, Vec::new()),
            );
        }

        let (source, target) = (
            self.migration.resolve_source(direction),
            self.migration.resolve_target(direction),
        );
        let body = match (&conversion.from.kind, &conversion.to.kind) {
            (TypeKind::Struct { .. }, TypeKind::Struct { .. }) => {
                let target_properties = target.resolve_struct_properties(conversion.to);
                let properties = self.convert_properties(
                    direction,
                    &source.resolve_struct_properties(conversion.from),
                    &target_properties,
                    VALUE,
                );

                vec![ts.create_return(Some(self.construct(
                    &to_class,
                    !target_properties.is_empty(),
                    properties,
                )))]
            }
            (TypeKind::Union(from_variants), TypeKind::Union(to_variants)) => {
                let mut body: Vec<Statement<'a>> = from_variants
                    .iter()
                    .map(|variant| {
                        let pair = TypeMigration::find_pair(direction, variant, to_variants)
                            .expect("an automatic conversion pairs every variant");

                        self.generate_variant_case(
                            conversion,
                            variant,
                            pair,
                            &from_class,
                            &to_class,
                        )
                    })
                    .collect();

                body.push(ts.create_throw(ts.create_new(
                    ts.create_id(RANGE_ERROR),
                    vec![ts.create_string_literal(&format!(
                        "no variant of `{}`",
                        conversion.from.name
                    ))],
                )));

                body
            }
            (TypeKind::Enumeration(from_members), TypeKind::Enumeration(to_members)) => self
                .generate_member_cases(
                    conversion,
                    from_members,
                    to_members,
                    &from_class,
                    &to_class,
                ),
            _ => unreachable!("an automatic conversion converts a type to one of its kind"),
        };

        ts.create_method(
            SPAN,
            &name,
            vec![parameter()],
            ts.create_type(&to_class, Vec::new()),
            body,
            ModifierContainer::NONE,
        )
    }

    fn generate_variant_case(
        &self,
        conversion: &TypeConversion<'_>,
        from: &Variant,
        to: &Variant,
        from_class: &str,
        to_class: &str,
    ) -> Statement<'a> {
        let ts = self.ts;
        let direction = conversion.direction;
        let (source, target) = (
            self.migration.resolve_source(direction),
            self.migration.resolve_target(direction),
        );
        let from_variant = format!("{from_class}.{}", from.name);
        let to_variant = format!("{to_class}.{}", to.name);
        let value = match (&from.payload, &to.payload) {
            (Payload::Value(from_value), Payload::Value(to_value)) => {
                let path = format!("{VALUE}.{VALUE}");
                let value = self.convert(
                    direction,
                    &source.resolve_shape(from_value),
                    &target.resolve_shape(to_value),
                    &|| ts.create_path(&path),
                );

                self.construct(&to_variant, true, vec![(VALUE.to_owned(), value)])
            }
            (Payload::Fields(from_fields), Payload::Fields(to_fields)) => {
                let target_properties = target.flatten_fields(to_fields);
                let properties = self.convert_properties(
                    direction,
                    &source.flatten_fields(from_fields),
                    &target_properties,
                    VALUE,
                );

                self.construct(&to_variant, !target_properties.is_empty(), properties)
            }
            _ => self.construct(&to_variant, false, Vec::new()),
        };

        ts.create_if(
            ts.create_binary(
                ts.create_id(VALUE),
                BinaryOperator::Instanceof,
                ts.create_path(&from_variant),
            ),
            vec![ts.create_return(Some(value))],
            None,
        )
    }

    /// The statements converting an enumeration member: a cast when each member pairs with one of the same value,
    /// else a comparison with each member.
    fn generate_member_cases(
        &self,
        conversion: &TypeConversion<'_>,
        from: &[Member],
        to: &[Member],
        from_class: &str,
        to_class: &str,
    ) -> Vec<Statement<'a>> {
        let ts = self.ts;
        let direction = conversion.direction;
        let to_values: Vec<_> = Member::resolve_values(to).collect();
        let pairs: Vec<_> = Member::resolve_values(from)
            .map(|(value, member)| {
                let pair = TypeMigration::find_pair(direction, member, to)
                    .expect("an automatic conversion pairs every member");
                let pair_value = to_values
                    .iter()
                    .find(|(_, candidate)| std::ptr::eq(*candidate, pair))
                    .map(|(value, _)| *value);

                (value, member, pair, pair_value == Some(value))
            })
            .collect();

        if pairs.iter().all(|(_, _, _, same)| *same) {
            return vec![ts.create_return(Some(ts.create_as(
                ts.create_as(ts.create_id(VALUE), ts.create_unknown_type()),
                ts.create_type(to_class, Vec::new()),
            )))];
        }

        let mut body: Vec<Statement<'a>> =
            pairs
                .into_iter()
                .map(|(_, member, pair, _)| {
                    ts.create_if(
                        ts.create_binary(
                            ts.create_id(VALUE),
                            BinaryOperator::StrictEquality,
                            ts.create_path(&format!("{from_class}.{}", member.name)),
                        ),
                        vec![ts.create_return(Some(
                            ts.create_path(&format!("{to_class}.{}", pair.name)),
                        ))],
                        None,
                    )
                })
                .collect();

        body.push(ts.create_throw(ts.create_new(
            ts.create_id(RANGE_ERROR),
            vec![ts.create_string_literal(&format!("no member of `{}`", conversion.from.name))],
        )));

        body
    }
}
