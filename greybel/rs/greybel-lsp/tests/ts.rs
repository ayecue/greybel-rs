//! The TypeScript greybel-project's types of the server's settings, generated from `schemas/language-server`; they
//! import the types of `greybel.json` from the package's `manifest.generated.ts`. Set `UPDATE_TS=1` to regenerate them.

use std::path::Path;

use greybel_test_support::definition::protocols::typescript;
use oxc_allocator::Allocator;
use typecast_ts::{JsonCodec, TsRequirementBuilder};
use typedef_schema::{RequirementTable, Schema, SchemaLibrary};
use typedef_ts::{Ts, TsDeclarationBuilder, TsImportTable, TsTypeMapper};

use crate::support::ts::SETTINGS_HEADER;

#[test]
fn should_generate_the_settings_types_of_the_typescript_package() {
    let schemas = Path::new(env!("SCHEMAS"));
    let history = SchemaLibrary::new([schemas.to_owned()])
        .load::<Schema>(&schemas.join("language-server"))
        .expect("schemas/language-server loads");
    let version = history.latest().expect("a version");
    let schema = &version.definition;
    let requirements = RequirementTable::of(schema);
    let allocator = Allocator::default();
    let ts = Ts::new(&allocator);
    let arguments = TsRequirementBuilder::new(&ts, &requirements);
    let codec = JsonCodec::new(&ts, schema, &version.additions, &arguments);
    let types = TsTypeMapper::new(&ts);
    let mut statements =
        TsImportTable::new([("greybel", "./manifest.generated.js")]).generate_imports(&ts, schema);

    statements.extend(arguments.patterns());
    statements.extend(
        TsDeclarationBuilder::new(&types, schema)
            .with_codec(&codec)
            .generate_declarations(),
    );
    typescript("greybel-project").assert_up_to_date(
        "src/language-server.generated.ts",
        format!("{SETTINGS_HEADER}{}", ts.print(statements)),
    );
}
