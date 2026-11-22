//! The TypeScript greybel-project: its types of `greybel.json`, generated from `schemas/greybel`, and the cases it has
//! to read as this crate does: the settings, the profile applied and the `#envar` values, or that the file is rejected.
//! Set `UPDATE_TS=1` to regenerate them.

use std::path::Path;

use greybel_test_support::definition::protocols::typescript;
use oxc_allocator::Allocator;
use serde_json::{Value, json};
use typecast_ts::{JsonCodec, TsRequirementBuilder};
use typedef_schema::{RequirementTable, Schema, VersionHistory};
use typedef_ts::{Ts, TsDeclarationBuilder, TsTypeMapper};

use crate::support::ts::{MANIFEST_HEADER, ProjectCase, read_case};

#[test]
fn should_generate_the_manifest_types_of_the_typescript_package() {
    let folder = Path::new(env!("SCHEMAS")).join("greybel");
    let history = VersionHistory::<Schema>::load(&folder).expect("schemas/greybel loads");
    let version = history.latest().expect("a version");
    let schema = &version.definition;
    let requirements = RequirementTable::of(schema);
    let allocator = Allocator::default();
    let ts = Ts::new(&allocator);
    let arguments = TsRequirementBuilder::new(&ts, &requirements);
    let codec = JsonCodec::new(&ts, schema, &version.additions, &arguments);
    let types = TsTypeMapper::new(&ts);
    let mut statements = arguments.patterns();

    statements.extend(
        TsDeclarationBuilder::new(&types, schema)
            .with_codec(&codec)
            .generate_declarations(),
    );
    typescript("greybel-project").assert_up_to_date(
        "src/manifest.generated.ts",
        format!("{MANIFEST_HEADER}{}", ts.print(statements)),
    );
}

#[test]
fn should_describe_the_manifest_cases_of_the_typescript_package() {
    let cases: Vec<Value> = ProjectCase::all()
        .into_iter()
        .map(|case| {
            let result = read_case(&case);

            json!({
                "name": case.name,
                "files": case.files,
                "profile": case.profile,
                "result": result,
            })
        })
        .collect();

    typescript("greybel-project").assert_up_to_date(
        "test/manifest-cases.json",
        format!(
            "{}\n",
            serde_json::to_string_pretty(&cases).expect("JSON serializes")
        ),
    );
}
