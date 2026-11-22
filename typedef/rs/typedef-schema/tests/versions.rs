use typedef_schema::{Schema, TypeKind, Version, VersionHistory};

use crate::support::versions::{SETTINGS_1_0, SETTINGS_1_1, SchemaFolder, describe_error};

#[test]
fn should_record_the_minor_that_introduced_each_field_and_member() {
    let versions = VersionHistory::<Schema>::of_sources(
        "settings",
        &[
            (Version::new(1, 0), SETTINGS_1_0),
            (Version::new(1, 1), SETTINGS_1_1),
        ],
    )
    .expect("the versions to load");
    let latest = versions.latest().expect("a latest version");
    let settings = latest
        .definition
        .find_declaration("Settings")
        .expect("Settings");
    let level = latest.definition.find_declaration("Level").expect("Level");
    let TypeKind::Struct { fields, .. } = &settings.kind else {
        panic!("a struct");
    };
    let TypeKind::Enumeration(members) = &level.kind else {
        panic!("an enumeration");
    };

    assert_eq!(latest.version, Version::new(1, 1));
    assert_eq!(
        fields
            .iter()
            .map(|field| latest.additions.resolve_field_minor(field))
            .collect::<Vec<_>>(),
        [0, 0, 1]
    );
    assert_eq!(
        members
            .iter()
            .map(|member| latest.additions.resolve_member_minor(member))
            .collect::<Vec<_>>(),
        [0, 0, 1]
    );
}

#[test]
fn should_reject_a_minor_removing_a_type_or_renaming_a_field() {
    let removal = "enum Level { Warning, Error }\nstruct Settings { name: string, level?: Level }\nstruct Other {}";
    let rename = "enum Level { Warning, Error }\nstruct Settings { title: string, level?: Level }\nstruct Unused {}";

    let messages = [removal, rename].map(|newer| {
        describe_error(VersionHistory::<Schema>::of_sources(
            "settings",
            &[
                (Version::new(1, 0), SETTINGS_1_0),
                (Version::new(1, 1), newer),
            ],
        ))
    });

    assert_eq!(
        messages,
        [
            "settings/1.1.schema:0:0: removes the type `Unused`; only a new major version (2.0) may do that",
            "settings/1.1.schema:2:19: renames the field `name` to `title`; only a new major version (2.0) may do that",
        ]
    );
}

#[test]
fn should_reject_a_released_version_whose_layout_or_names_changed() {
    let folder = SchemaFolder::new("released", &[("1.0", SETTINGS_1_0)]);

    VersionHistory::<Schema>::release(&folder.path).expect("1.0 to be released");
    folder.write("1.0", "enum Level { Warning, Error }\nstruct Settings { name: string, level?: Level, extra?: u8 }\nstruct Unused {}");

    let layout = describe_error(VersionHistory::<Schema>::load(&folder.path));

    folder.write(
        "1.0",
        "enum Level { Warning, Error }\nstruct Settings { title: string, level?: Level }\nstruct Unused {}",
    );

    let names = describe_error(VersionHistory::<Schema>::load(&folder.path));

    assert_eq!(
        [layout, names].map(|message| message.rsplit(": ").next().map(str::to_owned)),
        [
            "1.0 changed its layout after it was released; give the change a new version",
            "1.0 changed its names after it was released; give the change a new version",
        ]
        .map(|message| Some(message.to_owned()))
    );
}

#[test]
fn should_write_the_layout_and_names_fingerprints_of_a_release() {
    let folder = SchemaFolder::new(
        "fingerprints",
        &[("1.0", SETTINGS_1_0), ("1.1", SETTINGS_1_1)],
    );

    let released =
        VersionHistory::<Schema>::release(&folder.path).expect("the versions to be released");
    let versions =
        VersionHistory::<Schema>::load(&folder.path).expect("the released versions to load");
    let text =
        std::fs::read_to_string(folder.path.join("fingerprints.json")).expect("fingerprints.json");
    let expected: Vec<String> = versions
        .all()
        .iter()
        .map(|version| {
            format!(
                "  \"{}\": {{ \"layout\": {}, \"names\": {} }}",
                version.version, version.fingerprint, version.name_fingerprint
            )
        })
        .collect();

    assert_eq!(released, [Version::new(1, 0), Version::new(1, 1)]);
    assert_eq!(text, format!("{{\n{}\n}}\n", expected.join(",\n")));
}

#[test]
fn should_reject_a_minor_changing_what_an_item_renames() {
    let message = describe_error(VersionHistory::<Schema>::of_sources(
        "renames",
        &[
            (Version::new(2, 0), "struct A { b: u8 }"),
            (Version::new(2, 1), "struct A { b: u8 renames c }"),
        ],
    ));

    assert_eq!(
        message,
        "renames/2.1.schema:1:12: changes the previous major's item that `b` renames; only a new major version (3.0) may do that"
    );
}
