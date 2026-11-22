mod conversion;
mod methods;

use typedef_schema::{Direction, Name, TypeMigration};

use crate::ast::Ts;
use crate::type_mapper::TsTypeMapper;

const VALUE: &str = "value";
const ITEM: &str = "item";
const ENTRY: &str = "entry";
const OBJECT: &str = "Object";
const MAP: &str = "Map";
const ARRAY: &str = "Array";
const RANGE_ERROR: &str = "RangeError";

/// TypeScript conversions of values between two consecutive majors: a method of the migration class for each declared
/// type a conversion uses, with a body when the conversion is automatic and abstract when it is written by hand.
pub struct TsMigrationBuilder<'t, 'a> {
    ts: &'t Ts<'a>,
    migration: &'t TypeMigration<'t>,
    older: TsTypeMapper<'t, 'a>,
    newer: TsTypeMapper<'t, 'a>,
}

impl<'t, 'a> TsMigrationBuilder<'t, 'a> {
    /// The conversions of `migration`'s types, which the modules imported as `older` and `newer` declare.
    #[must_use]
    pub fn new(
        ts: &'t Ts<'a>,
        migration: &'t TypeMigration<'t>,
        older: &'t str,
        newer: &'t str,
    ) -> Self {
        Self {
            ts,
            migration,
            older: TsTypeMapper::new(ts).with_namespace(older),
            newer: TsTypeMapper::new(ts).with_namespace(newer),
        }
    }

    /// The types of the major values of `direction` convert from.
    #[must_use]
    pub fn resolve_source_types(&self, direction: Direction) -> &TsTypeMapper<'t, 'a> {
        if direction.is_from_newer() {
            &self.newer
        } else {
            &self.older
        }
    }

    /// The types of the major values of `direction` convert to.
    #[must_use]
    pub fn resolve_target_types(&self, direction: Direction) -> &TsTypeMapper<'t, 'a> {
        self.resolve_source_types(direction.reverse())
    }

    /// The method converting values of the newer major's `newer` type in `direction`, such as `upSettings`.
    #[must_use]
    pub fn to_method_name(direction: Direction, newer: &str) -> String {
        format!(
            "{}{}",
            direction.prefix(),
            Name::of_pascal(newer).to_pascal()
        )
    }
}
