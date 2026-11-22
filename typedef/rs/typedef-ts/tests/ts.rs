use oxc_allocator::Allocator;
use typedef_schema::{Schema, TypeMigration};
use typedef_test_support::GeneratedFixture;
use typedef_ts::{Ts, TsDeclarationBuilder, TsMigrationBuilder, TsTypeMapper};

use crate::support::ts::{HEADER, MIGRATION_HEADER, create_major_header};

#[test]
fn should_generate_the_declarations_of_the_fixture() {
    let fixture = GeneratedFixture::new(
        "declarations",
        "ts/typedef-core/test/declarations.generated.ts",
        "UPDATE_TS",
        "typedef-ts",
    );
    let schema = Schema::parse(&fixture.read_source()).unwrap();
    let allocator = Allocator::default();
    let ts = Ts::new(&allocator);
    let types = TsTypeMapper::new(&ts);
    let declarations = TsDeclarationBuilder::new(&types, &schema).generate_declarations();

    fixture.assert_up_to_date(&format!("{HEADER}{}", ts.print(declarations)));
}

#[test]
fn should_generate_the_migration_of_the_fixture() {
    let schemas = [1, 2].map(|major| {
        Schema::parse(&GeneratedFixture::read_fixture(&format!(
            "migration/{major}.0"
        )))
        .unwrap()
    });
    let allocator = Allocator::default();
    let ts = Ts::new(&allocator);
    let types = TsTypeMapper::new(&ts);

    for (schema, (major, name)) in schemas.iter().zip([(1, "older"), (2, "newer")]) {
        let fixture = GeneratedFixture::new(
            &format!("migration/{major}.0"),
            &format!("ts/typedef-core/test/migration.{name}.generated.ts"),
            "UPDATE_TS",
            "typedef-ts",
        );
        let declarations = TsDeclarationBuilder::new(&types, schema).generate_declarations();

        fixture.assert_up_to_date(&format!(
            "{}{}",
            create_major_header(major),
            ts.print(declarations)
        ));
    }

    let fixture = GeneratedFixture::new(
        "migration/2.0",
        "ts/typedef-core/test/migration.generated.ts",
        "UPDATE_TS",
        "typedef-ts",
    );
    let migration = TypeMigration::new(&schemas[0], &schemas[1]).unwrap();
    let class =
        TsMigrationBuilder::new(&ts, &migration, "older", "newer").generate_class("Migration");

    fixture.assert_up_to_date(&format!("{MIGRATION_HEADER}{}", ts.print(vec![class])));
}
