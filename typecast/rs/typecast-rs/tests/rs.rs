use std::path::Path;

use quote::quote;
use typecast_binary_layout::BinaryLayout;
use typecast_rs::{BinaryCodec, BinaryTypeMapper, JsonCodec};
use typedef_rs::{RustDeclarationBuilder, RustTypeMapper, RustValidation};
use typedef_schema::{AdditionTable, RequirementTable, Schema, SchemaLibrary};
use typedef_test_support::{DECLARATION_RENAMES, GeneratedFixture};

use crate::support::{FILL_HEADER, HEADER};

#[test]
fn should_generate_the_binary_codec_of_the_fixture() {
    let fixture = GeneratedFixture::with_path(
        "declarations",
        Path::new(env!("TYPECAST")).join("rs/typecast-binary/tests/support/declarations.rs"),
        "UPDATE_RS",
        "typecast-rs",
    );
    let schema = fixture.read_schema(DECLARATION_RENAMES);
    let additions = AdditionTable::EMPTY;
    let layout = BinaryLayout::new(&schema, &additions);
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
fn should_generate_the_binary_codec_with_minor_fills() {
    let fixture = GeneratedFixture::with_path(
        "fill",
        Path::new(env!("TYPECAST")).join("rs/typecast-binary/tests/support/fill.rs"),
        "UPDATE_RS",
        "typecast-rs",
    );
    let folder = Path::new(env!("TYPEDEF")).join("fixtures/fill");
    let history = SchemaLibrary::new([folder.parent().expect("a fixture root").to_owned()])
        .load::<Schema>(&folder)
        .expect("the fill fixture loads");
    let version = history.latest().expect("a fill version");
    let layout = BinaryLayout::new(&version.definition, &version.additions);
    let types = BinaryTypeMapper::new(&layout, None);
    let codec = BinaryCodec::new(&types);
    let patterns = types.validation().generate_pattern_tables();
    let declarations = RustDeclarationBuilder::new(types.rust(), types.validation())
        .with_codec(&codec)
        .generate_declarations();
    let file = syn::parse2(quote!(#patterns #declarations)).unwrap();

    fixture.assert_up_to_date(&format!("{FILL_HEADER}{}", prettyplease::unparse(&file)));
}

#[test]
fn should_generate_the_json_codec_of_the_fixture() {
    let fixture = GeneratedFixture::with_path(
        "declarations",
        Path::new(env!("TYPECAST")).join("rs/typecast-json/tests/support/declarations.rs"),
        "UPDATE_RS",
        "typecast-rs",
    );
    let schema = fixture.read_schema(DECLARATION_RENAMES);
    let requirements = RequirementTable::new(&schema);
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

#[test]
fn should_generate_the_json_codec_with_minor_fills() {
    let fixture = GeneratedFixture::with_path(
        "fill",
        Path::new(env!("TYPECAST")).join("rs/typecast-json/tests/support/fill.rs"),
        "UPDATE_RS",
        "typecast-rs",
    );
    let folder = Path::new(env!("TYPEDEF")).join("fixtures/fill");
    let history = SchemaLibrary::new([folder.parent().expect("a fixture root").to_owned()])
        .load::<Schema>(&folder)
        .expect("the fill fixture loads");
    let version = history.latest().expect("a fill version");
    let requirements = RequirementTable::new(&version.definition);
    let rust = RustTypeMapper::new(&version.definition, None);
    let validation = RustValidation::new(&version.definition, &requirements);
    let codec = JsonCodec::new(&rust, &validation, &version.additions);
    let patterns = validation.generate_pattern_tables();
    let declarations = RustDeclarationBuilder::new(&rust, &validation)
        .with_codec(&codec)
        .generate_declarations();
    let file = syn::parse2(quote!(#patterns #declarations)).unwrap();

    fixture.assert_up_to_date(&format!("{FILL_HEADER}{}", prettyplease::unparse(&file)));
}
