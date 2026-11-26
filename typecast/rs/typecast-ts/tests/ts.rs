use std::path::Path;

use oxc_allocator::Allocator;
use typecast_binary_layout::BinaryLayout;
use typecast_ts::{BinaryCodec, BinaryStatementBuilder, JsonCodec, TsRequirementBuilder};
use typedef_schema::{AdditionTable, RequirementTable, Schema, SchemaLibrary};
use typedef_test_support::GeneratedFixture;
use typedef_ts::{Ts, TsDeclarationBuilder, TsImportTable, TsTypeMapper};

use crate::support::{HEADER, JSON_HEADER, create_import_header};

#[test]
fn should_generate_the_binary_codec_of_the_fixture() {
    let fixture = GeneratedFixture::with_path(
        "declarations",
        Path::new(env!("TYPECAST")).join("ts/typecast-binary/test/declarations.generated.ts"),
        "UPDATE_TS",
        "typecast-ts",
    );
    let schema = Schema::parse(&fixture.read_source()).unwrap();
    let additions = AdditionTable::EMPTY;
    let layout = BinaryLayout::of(&schema, &additions);
    let allocator = Allocator::default();
    let ts = Ts::new(&allocator);
    let statements = BinaryStatementBuilder::new(&ts, &layout);
    let codec = BinaryCodec::new(&statements);
    let declarations = TsDeclarationBuilder::new(statements.types(), &schema)
        .with_codec(&codec)
        .generate_declarations();

    fixture.assert_up_to_date(&format!("{HEADER}{}", ts.print(declarations)));
}

#[test]
fn should_generate_the_json_codec_of_the_fixture() {
    let fixture = GeneratedFixture::with_path(
        "declarations",
        Path::new(env!("TYPECAST")).join("ts/typecast-json/test/declarations.generated.ts"),
        "UPDATE_TS",
        "typecast-ts",
    );
    let schema = Schema::parse(&fixture.read_source()).unwrap();
    let additions = AdditionTable::EMPTY;
    let requirements = RequirementTable::of(&schema);
    let allocator = Allocator::default();
    let ts = Ts::new(&allocator);
    let arguments = TsRequirementBuilder::new(&ts, &requirements);
    let codec = JsonCodec::new(&ts, &schema, &additions, &arguments);
    let types = TsTypeMapper::new(&ts);
    let mut statements = arguments.patterns();

    statements.extend(
        TsDeclarationBuilder::new(&types, &schema)
            .with_codec(&codec)
            .generate_declarations(),
    );

    fixture.assert_up_to_date(&format!("{JSON_HEADER}{}", ts.print(statements)));
}

#[test]
fn should_generate_the_json_codec_of_the_schemas_that_import_another() {
    let fixtures = Path::new(env!("TYPEDEF")).join("fixtures");
    let mut library = SchemaLibrary::new([fixtures.clone()]);
    let modules = TsImportTable::new([("limits", "./limits.generated.js")]);

    for name in ["limits", "screen", "panel"] {
        let history = library
            .load::<Schema>(&fixtures.join(name))
            .expect("the fixture loads");
        let version = history.latest().expect("a version");
        let schema = &version.definition;
        let requirements = RequirementTable::of(schema);
        let allocator = Allocator::default();
        let ts = Ts::new(&allocator);
        let arguments = TsRequirementBuilder::new(&ts, &requirements);
        let codec = JsonCodec::new(&ts, schema, &version.additions, &arguments);
        let types = TsTypeMapper::new(&ts);
        let mut statements = modules.generate_imports(&ts, schema);

        statements.extend(arguments.patterns());
        statements.extend(
            TsDeclarationBuilder::new(&types, schema)
                .with_codec(&codec)
                .generate_declarations(),
        );

        GeneratedFixture::with_path(
            name,
            Path::new(env!("TYPECAST")).join(format!("ts/typecast-json/test/{name}.generated.ts")),
            "UPDATE_TS",
            "typecast-ts",
        )
        .assert_up_to_date(&format!(
            "{}{}",
            create_import_header(name),
            ts.print(statements)
        ));
    }
}
