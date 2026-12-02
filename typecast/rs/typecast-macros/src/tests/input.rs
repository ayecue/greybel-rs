use crate::codecs::CodecSet;
use crate::input::SchemaInput;

#[test]
fn should_read_the_major_and_the_codecs() {
    let input =
        syn::parse_str::<SchemaInput>(r#""$SCHEMAS/greybel", codecs = [json, binary], major = 1"#)
            .expect("parses");

    assert_eq!(
        (input.major, input.codecs),
        (
            1,
            CodecSet {
                binary: true,
                json: true,
                termbase: false
            }
        )
    );
}

#[test]
fn should_reject_unknown_repeated_or_missing_codecs() {
    let sources = [
        r#""s", major = 1, codecs = [xml]"#,
        r#""s", major = 1, codecs = [json, json]"#,
        r#""s", major = 1, codecs = []"#,
        r#""s", major = 1"#,
    ];

    let errors = sources.map(|source| {
        syn::parse_str::<SchemaInput>(source)
            .err()
            .map(|error| error.to_string())
    });

    assert_eq!(
        errors,
        [
            Some("expected `binary`, `json` or `termbase`".to_owned()),
            Some("duplicate codec `json`".to_owned()),
            Some(
                "expected at least one codec, such as `[json]`; typedef-macros declares types without codecs"
                    .to_owned()
            ),
            Some("missing `codecs`, such as `codecs = [json]`".to_owned()),
        ]
    );
}
