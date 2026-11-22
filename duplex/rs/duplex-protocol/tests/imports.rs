use duplex_protocol::Definition;
use typedef_schema::{TypeKind, Version, VersionHistory};

use crate::support::imports::SchemaRoot;

const POINT: &str = "struct Point { x: f64, label?: string }\nenum Axis { X, Y }";
const POINT_1_1: &str = "struct Point { x: f64, label?: string, z?: f64 }\nenum Axis { X, Y }";
const NOTE: &str =
    "protocol P = \"p\" { client C { message Note { point: Point, axis: Axis } } provider D {} }";

#[test]
fn should_fingerprint_an_imported_type_like_a_declared_one() {
    let root = SchemaRoot::new("protocol-imports", "geometry", &[("1.0", POINT)]);
    let imported = Definition::parse_in(
        &format!("use core 1.0;\nuse geometry 1.0;\n{NOTE}"),
        &mut root.library(),
    )
    .expect("the import to resolve");
    let declared = Definition::parse(&format!("use core 1.0;\n{NOTE}\n{POINT}"))
        .expect("the declared types to parse");

    assert_eq!(imported.fingerprint(), declared.fingerprint());
}

#[test]
fn should_count_the_additions_of_an_imported_type_from_the_protocol_s_versions() {
    let root = SchemaRoot::new(
        "protocol-import-additions",
        "geometry",
        &[("1.0", POINT), ("1.1", POINT_1_1)],
    );
    let mut library = root.library();

    library
        .release::<typedef_schema::Schema>(&root.path.join("geometry"))
        .expect("geometry to be released");

    let imported = library
        .read_sources::<Definition>(
            "test",
            &[
                (
                    Version::new(1, 0),
                    &format!("use core 1.0;\nuse geometry 1.0;\n{NOTE}"),
                ),
                (
                    Version::new(1, 1),
                    &format!("use core 1.0;\nuse geometry 1.1;\n{NOTE}"),
                ),
            ],
        )
        .expect("a minor to import a newer minor of a schema");
    let declared = VersionHistory::<Definition>::of_sources(
        "test",
        &[
            (
                Version::new(1, 0),
                &format!("use core 1.0;\n{NOTE}\n{POINT}"),
            ),
            (
                Version::new(1, 1),
                &format!("use core 1.0;\n{NOTE}\n{POINT_1_1}"),
            ),
        ],
    )
    .expect("the declared types to parse");
    let latest = imported.latest().expect("a latest version");
    let point = latest
        .definition
        .schema()
        .find_declaration("Point")
        .expect("the imported `Point`");
    let TypeKind::Struct { fields, .. } = &point.kind else {
        panic!("a struct");
    };

    assert_eq!(
        fields
            .iter()
            .map(|field| latest.additions.types().resolve_field_minor(field))
            .collect::<Vec<_>>(),
        [0, 0, 1]
    );
    assert_eq!(
        imported
            .all()
            .iter()
            .map(|version| version.fingerprint)
            .collect::<Vec<_>>(),
        declared
            .all()
            .iter()
            .map(|version| version.fingerprint)
            .collect::<Vec<_>>()
    );
}
