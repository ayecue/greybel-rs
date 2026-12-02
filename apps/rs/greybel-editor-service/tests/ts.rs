use std::path::Path;

use oxc_allocator::Allocator;
use typecast_json_ts::JsonCodec;
use typecast_ts::TsRequirementBuilder;
use typedef_schema::{RequirementTable, Schema, SchemaLibrary};
use typedef_ts::{Ts, TsDeclarationBuilder, TsTypeMapper};

use crate::support::bindings::{TS_HEADER, assert_up_to_date};

#[test]
fn should_generate_the_types_of_the_typescript_client() {
    let schemas = Path::new(env!("SCHEMAS"));
    let history = SchemaLibrary::new([schemas.to_owned()])
        .load::<Schema>(&schemas.join("editor-service"))
        .expect("schemas/editor-service loads");
    let version = history.latest().expect("a version");
    let schema = &version.definition;
    let requirements = RequirementTable::new(schema);
    let allocator = Allocator::default();
    let ts = Ts::new(&allocator);
    let arguments = TsRequirementBuilder::new(&ts, &requirements);
    let codec = JsonCodec::new(&ts, schema, &version.additions, &arguments);
    let types = TsTypeMapper::new(&ts);
    let mut statements = arguments.generate_patterns();

    statements.extend(
        TsDeclarationBuilder::new(&types, schema)
            .with_codec(&codec)
            .generate_declarations(),
    );
    assert_up_to_date(
        &Path::new(env!("GREYBEL_TS"))
            .join("greybel-editor-service-client/src/editor-service.generated.ts"),
        &format!("{TS_HEADER}{}", ts.print(statements)),
    );
}
