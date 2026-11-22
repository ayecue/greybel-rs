use std::path::Path;

use oxc_allocator::Allocator;
use typecast_binary_layout::BinaryLayout;
use typecast_ts::{BinaryCodec, BinaryStatementBuilder, JsonCodec, TsRequirementBuilder};
use typedef_schema::{AdditionTable, RequirementTable, Schema};
use typedef_test_support::GeneratedFixture;
use typedef_ts::{Ts, TsDeclarationBuilder, TsTypeMapper};

use crate::support::{HEADER, JSON_HEADER};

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
