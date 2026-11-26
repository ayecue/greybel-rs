use crate::input::SchemaInput;

#[test]
fn should_read_the_major() {
    let input = syn::parse_str::<SchemaInput>(r#""$SCHEMAS/greybel", major = 2,"#).expect("parses");

    assert_eq!(input.major, 2);
}

#[test]
fn should_require_the_major_and_reject_other_options() {
    let sources = [r#""$SCHEMAS/greybel""#, r#""$SCHEMAS/greybel", minor = 1"#];

    let errors = sources.map(|source| {
        syn::parse_str::<SchemaInput>(source)
            .err()
            .map(|error| error.to_string())
    });

    assert_eq!(
        errors,
        [
            Some("the macro requires the major, such as `major = 1`".to_owned()),
            Some("expected `major` or `imports`".to_owned())
        ]
    );
}

#[test]
fn should_reject_a_major_the_folder_has_no_versions_of() {
    let input = syn::parse_str::<SchemaInput>(r#""$TYPEDEF/fixtures/migration", major = 3"#)
        .expect("parses");

    assert_eq!(
        input.expand().err().map(|error| error.to_string()),
        Some("the folder has no versions of 3.x".to_owned())
    );
}

#[test]
fn should_require_the_module_of_each_imported_schema() {
    let input =
        syn::parse_str::<SchemaInput>(r#""$TYPEDEF/fixtures/screen", major = 1"#).expect("parses");

    assert_eq!(
        input.expand().err().map(|error| error.to_string()),
        Some(
            "the schema imports `limits`; name the module declaring its types, such as `imports = { limits = my_crate::limits }`"
                .to_owned()
        )
    );
}
