use std::path::Path;

use oxc_allocator::Allocator;
use typecast_json_ts::JsonCodec;
use typecast_ts::TsRequirementBuilder;
use typedef_schema::{AdditionTable, RequirementTable, Schema, SchemaLibrary};
use typedef_test_support::{DECLARATION_RENAMES, GeneratedFixture};
use typedef_ts::{Ts, TsDeclarationBuilder, TsImportTable, TsTypeMapper};

use crate::support::{JSON_HEADER, create_json_import_header};

#[test]
fn should_generate_the_json_codec_of_the_fixture() {
    let fixture = GeneratedFixture::with_path(
        "declarations",
        Path::new(env!("TYPECAST")).join("ts/typecast-json/test/declarations.generated.ts"),
        "UPDATE_TS",
        "typecast-json-ts",
    );
    let schema = fixture.read_schema(DECLARATION_RENAMES);
    let additions = AdditionTable::EMPTY;
    let requirements = RequirementTable::new(&schema);
    let allocator = Allocator::default();
    let ts = Ts::new(&allocator);
    let requirement_builder = TsRequirementBuilder::new(&ts, &requirements);
    let codec = JsonCodec::new(&ts, &schema, &additions, &requirement_builder);
    let types = TsTypeMapper::new(&ts);
    let mut statements = requirement_builder.generate_patterns();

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
    let modules = TsImportTable::new([
        ("limits", "./limits.generated.js"),
        ("ruler", "./ruler.generated.js"),
    ]);

    for name in ["limits", "screen", "panel", "ruler", "gauge", "fill"] {
        let history = library
            .load::<Schema>(&fixtures.join(name))
            .expect("the fixture loads");
        let version = history.latest().expect("a version");
        let schema = &version.definition;
        let requirements = RequirementTable::new(schema);
        let allocator = Allocator::default();
        let ts = Ts::new(&allocator);
        let requirement_builder = TsRequirementBuilder::new(&ts, &requirements);
        let codec = JsonCodec::new(&ts, schema, &version.additions, &requirement_builder);
        let types = TsTypeMapper::new(&ts);
        let mut statements = modules.generate_imports(&ts, schema);

        statements.extend(requirement_builder.generate_patterns());
        statements.extend(
            TsDeclarationBuilder::new(&types, schema)
                .with_codec(&codec)
                .generate_declarations(),
        );

        GeneratedFixture::with_path(
            name,
            Path::new(env!("TYPECAST")).join(format!("ts/typecast-json/test/{name}.generated.ts")),
            "UPDATE_TS",
            "typecast-json-ts",
        )
        .assert_up_to_date(&format!(
            "{}{}",
            create_json_import_header(name),
            ts.print(statements)
        ));
    }
}
