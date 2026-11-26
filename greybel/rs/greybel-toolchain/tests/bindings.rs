//! The TypeScript greybel-vs types of the release feed, generated from `schemas/greybel-release`. Set `UPDATE_TS=1`
//! to regenerate them.

use std::path::Path;

use greybel_test_support::definition::protocols::app_typescript;
use oxc_allocator::Allocator;
use typecast_ts::{JsonCodec, TsRequirementBuilder};
use typedef_schema::{RequirementTable, Schema, SchemaLibrary};
use typedef_ts::{Ts, TsDeclarationBuilder, TsTypeMapper};

use crate::support::bindings::TS_HEADER;

#[test]
fn should_generate_the_release_feed_types_of_greybel_vs() {
    let schemas = Path::new(env!("SCHEMAS"));
    let history = SchemaLibrary::new([schemas.to_owned()])
        .load::<Schema>(&schemas.join("greybel-release"))
        .expect("schemas/greybel-release loads");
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
    app_typescript("greybel-vs", "greybel-toolchain").assert_up_to_date(
        "src/launcher/toolchain/release.generated.ts",
        format!("{TS_HEADER}{}", ts.print(statements)),
    );
}
