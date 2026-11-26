use quote::quote;
use typedef_rs::{RustDeclarationBuilder, RustMigrationBuilder, RustTypeMapper, RustValidation};
use typedef_schema::{Direction, RequirementTable, Schema, TypeMigration};
use typedef_test_support::GeneratedFixture;

use crate::support::rs::{HEADER, create_migration_header};

#[test]
fn should_generate_the_declarations_of_the_fixture() {
    let fixture = GeneratedFixture::new(
        "declarations",
        "rs/typedef-core/tests/support/declarations.rs",
        "UPDATE_RS",
        "typedef-rs",
    );
    let schema = Schema::parse(&fixture.read_source()).unwrap();
    let requirements = RequirementTable::new(&schema);
    let types = RustTypeMapper::new(&schema, None);
    let validation = RustValidation::new(&schema, &requirements);
    let tokens = RustDeclarationBuilder::new(&types, &validation).generate_declarations();
    let file = syn::parse2(tokens).unwrap();

    fixture.assert_up_to_date(&format!("{HEADER}{}", prettyplease::unparse(&file)));
}

#[test]
fn should_generate_the_migration_of_the_fixture() {
    generate_migration("migration");
}

#[test]
fn should_generate_the_rule_conversions_of_the_fixture() {
    generate_migration("conversion");
}

fn generate_migration(folder: &str) {
    let fixture = GeneratedFixture::new(
        folder,
        &format!("rs/typedef-core/tests/support/{folder}.rs"),
        "UPDATE_RS",
        "typedef-rs",
    );
    let older = GeneratedFixture::read_major(folder, 1);
    let newer = GeneratedFixture::read_major(folder, 2);
    let rules = GeneratedFixture::read_migration(folder, 2);
    let migration = TypeMigration::new(&older, &newer, &rules).unwrap();
    let (older_path, newer_path) = (syn::parse_quote!(older), syn::parse_quote!(newer));
    let declare = |schema: &Schema| {
        let requirements = RequirementTable::new(schema);
        let types = RustTypeMapper::new(schema, None);
        let validation = RustValidation::new(schema, &requirements);

        RustDeclarationBuilder::new(&types, &validation).generate_declarations()
    };
    let (older_declarations, newer_declarations) = (declare(&older), declare(&newer));
    let conversions = RustMigrationBuilder::new(&migration, &older_path, &newer_path)
        .generate_trait(
            &syn::parse_quote!(Migration),
            &[Direction::Up, Direction::Down],
        );
    let file = syn::parse2(quote! {
        pub mod older {
            #older_declarations
        }

        pub mod newer {
            #newer_declarations
        }

        #conversions
    })
    .unwrap();

    fixture.assert_up_to_date(&format!(
        "{}{}",
        create_migration_header(folder),
        prettyplease::unparse(&file)
    ));
}
