//! Set `UPDATE_TS=1` or `UPDATE_CS=1` to regenerate them.

use greybel_test_support::definition::protocols::{create_app_typescript, create_csharp};
use oxc_allocator::Allocator;
use typecast_binary_layout::BinaryLayout;
use typecast_binary_layout_ts::{BinaryCodec, BinaryStatementBuilder};
use typecast_binary_ts::Binary;
use typecast_cs::CsRequirementBuilder;
use typecast_json_cs::JsonCodec as CsJsonCodec;
use typecast_json_ts::JsonCodec as TsJsonCodec;
use typecast_ts::TsRequirementBuilder;
use typedef_cs::{CsCode, CsDeclarationBuilder};
use typedef_schema::RequirementTable;
use typedef_ts::{Ts, TsDeclarationBuilder};

use crate::support::bindings::{CS_HEADER, CS_NAMESPACE, TS_HEADER, load_history};

#[test]
fn should_generate_the_setup_types_of_greybel_vs() {
    let history = load_history();
    let version = history.latest().expect("a version");
    let schema = &version.definition;
    let requirements = RequirementTable::new(schema);
    let allocator = Allocator::default();
    let ts = Ts::new(&allocator);
    let arguments = TsRequirementBuilder::new(&ts, &requirements);
    let codec = TsJsonCodec::new(&ts, schema, &version.additions, &arguments);
    // The doctor protocol carries the types in binary.
    let layout = BinaryLayout::new(schema, &version.additions);
    let binary = BinaryStatementBuilder::new(&ts, &Binary, &layout);
    let binary_codec = BinaryCodec::new(&binary);
    let mut statements = arguments.generate_patterns();

    statements.extend(
        TsDeclarationBuilder::new(binary.types(), schema)
            .with_codec(&codec)
            .with_codec(&binary_codec)
            .generate_declarations(),
    );
    create_app_typescript("greybel-vs", "greyhack-setup").assert_up_to_date(
        "src/setup/setup.generated.ts",
        format!("{TS_HEADER}{}", ts.print(statements)),
    );
}

#[test]
fn should_generate_the_setup_types_of_the_test_support() {
    let history = load_history();
    let version = history.latest().expect("a version");
    let schema = &version.definition;
    let table = RequirementTable::new(schema);
    let requirements = CsRequirementBuilder::new(&table);
    let codec = CsJsonCodec::new(schema, &version.additions, &requirements);
    let declarations = CsDeclarationBuilder::new(schema).with_codec(&codec);
    let mut code = CsCode::default();

    code.write_line(CS_HEADER);
    code.write_line("#nullable enable");
    code.write_line("");
    code.write_line(format!("namespace {CS_NAMESPACE};"));
    code.write_line("");
    requirements.generate_patterns(&mut code);
    declarations.write_constants(&mut code);
    declarations.write_types(&mut code);
    create_csharp("greyhack-test-support/src/Setup", "greyhack-setup")
        .assert_up_to_date("SetupReport.g.cs", code.into_text());
}
