use std::path::Path;

use quote::quote;
use typecast_binary_layout::BinaryLayout;
use typecast_rs::{BinaryCodec, BinaryTypeMapper, JsonCodec};
use typedef_rs::{RustDeclarationBuilder, RustTypeMapper, RustValidation};
use typedef_schema::{AdditionTable, RequirementTable, Schema};
use typedef_test_support::GeneratedFixture;

use crate::support::HEADER;

#[test]
fn should_generate_the_binary_codec_of_the_fixture() {
    let fixture = GeneratedFixture::with_path(
        "declarations",
        Path::new(env!("TYPECAST")).join("rs/typecast-binary/tests/support/declarations.rs"),
        "UPDATE_RS",
        "typecast-rs",
    );
    let schema = Schema::parse(&fixture.read_source()).unwrap();
    let additions = AdditionTable::EMPTY;
    let layout = BinaryLayout::of(&schema, &additions);
    let types = BinaryTypeMapper::new(&layout, None);
    let codec = BinaryCodec::new(&types);
    let patterns = types.validation().generate_pattern_tables();
    let declarations = RustDeclarationBuilder::new(types.rust(), types.validation())
        .with_codec(&codec)
        .generate_declarations();
    let file = syn::parse2(quote!(#patterns #declarations)).unwrap();

    fixture.assert_up_to_date(&format!("{HEADER}{}", prettyplease::unparse(&file)));
}

#[test]
fn should_generate_the_json_codec_of_the_fixture() {
    let fixture = GeneratedFixture::with_path(
        "declarations",
        Path::new(env!("TYPECAST")).join("rs/typecast-json/tests/support/declarations.rs"),
        "UPDATE_RS",
        "typecast-rs",
    );
    let schema = Schema::parse(&fixture.read_source()).unwrap();
    let requirements = RequirementTable::of(&schema);
    let rust = RustTypeMapper::new(&schema, None);
    let validation = RustValidation::new(&schema, &requirements);
    let additions = AdditionTable::EMPTY;
    let codec = JsonCodec::new(&rust, &validation, &additions);
    let patterns = validation.generate_pattern_tables();
    let declarations = RustDeclarationBuilder::new(&rust, &validation)
        .with_codec(&codec)
        .generate_declarations();
    let file = syn::parse2(quote!(#patterns #declarations)).unwrap();

    fixture.assert_up_to_date(&format!("{HEADER}{}", prettyplease::unparse(&file)));
}
