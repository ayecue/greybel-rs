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
                json: true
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
            Some("expected `binary` or `json`".to_owned()),
            Some("`json` is named twice".to_owned()),
            Some(
                "name a codec, as `[json]`; typedef-macros declares the types without one"
                    .to_owned()
            ),
            Some("the macro needs its codecs, such as `codecs = [json]`".to_owned()),
        ]
    );
}
