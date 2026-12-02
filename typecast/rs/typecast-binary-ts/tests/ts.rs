use std::path::Path;

use oxc_allocator::Allocator;
use typecast_binary_layout::BinaryLayout;
use typecast_binary_layout_ts::{BinaryCodec, BinaryStatementBuilder};
use typecast_binary_ts::Binary;
use typedef_schema::{AdditionTable, Schema, SchemaLibrary};
use typedef_test_support::{DECLARATION_RENAMES, GeneratedFixture};
use typedef_ts::{Ts, TsDeclarationBuilder, TsImportTable};

use crate::support::{BINARY_HEADER, create_binary_import_header};

#[test]
fn should_generate_the_binary_codec_of_the_fixture() {
    let fixture = GeneratedFixture::with_path(
        "declarations",
        Path::new(env!("TYPECAST")).join("ts/typecast-binary/test/declarations.generated.ts"),
        "UPDATE_TS",
        "typecast-binary-ts",
    );
    let schema = fixture.read_schema(DECLARATION_RENAMES);
    let additions = AdditionTable::EMPTY;
    let layout = BinaryLayout::new(&schema, &additions);
    let allocator = Allocator::default();
    let ts = Ts::new(&allocator);
    let statement_builder = BinaryStatementBuilder::new(&ts, &Binary, &layout);
    let codec = BinaryCodec::new(&statement_builder);
    let declarations = TsDeclarationBuilder::new(statement_builder.types(), &schema)
        .with_codec(&codec)
        .generate_declarations();

    fixture.assert_up_to_date(&format!("{BINARY_HEADER}{}", ts.print(declarations)));
}

#[test]
fn should_generate_the_binary_codec_of_a_schema_importing_another_at_other_minors() {
    let fixtures = Path::new(env!("TYPEDEF")).join("fixtures");
    let mut library = SchemaLibrary::new([fixtures.clone()]);
    let modules = TsImportTable::new([("ruler", "./ruler.generated.js")]);

    for name in ["ruler", "gauge", "fill"] {
        let history = library
            .load::<Schema>(&fixtures.join(name))
            .expect("the fixture loads");
        let version = history.latest().expect("a version");
        let schema = &version.definition;
        let layout = BinaryLayout::new(schema, &version.additions);
        let allocator = Allocator::default();
        let ts = Ts::new(&allocator);
        let statement_builder = BinaryStatementBuilder::new(&ts, &Binary, &layout);
        let codec = BinaryCodec::new(&statement_builder);
        let mut declarations = modules.generate_imports(&ts, schema);

        declarations.extend(
            TsDeclarationBuilder::new(statement_builder.types(), schema)
                .with_codec(&codec)
                .generate_declarations(),
        );

        GeneratedFixture::with_path(
            name,
            Path::new(env!("TYPECAST"))
                .join(format!("ts/typecast-binary/test/{name}.generated.ts")),
            "UPDATE_TS",
            "typecast-binary-ts",
        )
        .assert_up_to_date(&format!(
            "{}{}",
            create_binary_import_header(name),
            ts.print(declarations)
        ));
    }
}
