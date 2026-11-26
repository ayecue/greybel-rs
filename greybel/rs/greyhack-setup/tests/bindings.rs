//! The TypeScript greybel-vs and C# test support types of `setup --json`, generated from `schemas/greyhack-setup`.
//! Set `UPDATE_TS=1` or `UPDATE_CS=1` to regenerate them.

use greybel_test_support::definition::protocols::{app_typescript, csharp};
use oxc_allocator::Allocator;
use typecast_cs::{CsRequirementBuilder, JsonCodec as CsJsonCodec};
use typecast_ts::{JsonCodec as TsJsonCodec, TsRequirementBuilder};
use typedef_cs::{CsCode, CsDeclarationBuilder};
use typedef_schema::RequirementTable;
use typedef_ts::{Ts, TsDeclarationBuilder, TsTypeMapper};

use crate::support::bindings::{CS_HEADER, CS_NAMESPACE, TS_HEADER, load_history};

#[test]
fn should_generate_the_setup_types_of_greybel_vs() {
    let history = load_history();
    let version = history.latest().expect("a version");
    let schema = &version.definition;
    let requirements = RequirementTable::of(schema);
    let allocator = Allocator::default();
    let ts = Ts::new(&allocator);
    let arguments = TsRequirementBuilder::new(&ts, &requirements);
    let codec = TsJsonCodec::new(&ts, schema, &version.additions, &arguments);
    let types = TsTypeMapper::new(&ts);
    let mut statements = arguments.patterns();

    statements.extend(
        TsDeclarationBuilder::new(&types, schema)
            .with_codec(&codec)
            .generate_declarations(),
    );
    app_typescript("greybel-vs", "greyhack-setup").assert_up_to_date(
        "src/setup/setup.generated.ts",
        format!("{TS_HEADER}{}", ts.print(statements)),
    );
}

#[test]
fn should_generate_the_setup_types_of_the_test_support() {
    let history = load_history();
    let version = history.latest().expect("a version");
    let schema = &version.definition;
    let table = RequirementTable::of(schema);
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
    csharp("greyhack-test-support/src/Setup", "greyhack-setup")
        .assert_up_to_date("SetupReport.g.cs", code.into_text());
}
