use typecast_binary::Binary;
use typecast_core::{Codec, ValidatedDecode};
use typecast_json::{Json, JsonReader};
use typedef_core::Validation;

use crate::support::imports::{limits, panel, screen};

#[test]
fn should_encode_the_imported_types_with_the_codecs_of_their_schema() {
    let screen = screen::Screen {
        limits: limits::Limits {
            text_per_line: 80,
            tags_per_line: Some(4),
        },
        level: limits::Level::Info,
        lines: 3,
    };
    let json = Json::to_bytes(&screen).expect("encodes");
    let binary = Binary::to_bytes(&screen).expect("encodes");

    assert_eq!(
        String::from_utf8(json.clone()).expect("JSON text"),
        r#"{"limits":{"textPerLine":80,"tagsPerLine":4},"level":"Info","lines":3}"#
    );
    assert_eq!(
        Json::from_bytes::<screen::Screen>(&json).expect("decodes"),
        screen
    );
    assert_eq!(
        Binary::from_bytes::<screen::Screen>(&binary).expect("decodes"),
        screen
    );
}

#[test]
fn should_write_the_fields_of_a_flattened_imported_struct_beside_its_own() {
    let terminal: screen::Terminal =
        Json::from_bytes(br#"{"name":"t","textPerLine":40}"#).expect("decodes");

    assert_eq!(
        (terminal.name.as_str(), terminal.limits.text_per_line),
        ("t", 40)
    );
    assert_eq!(
        String::from_utf8(Json::to_bytes(&terminal).expect("encodes")).expect("JSON text"),
        r#"{"name":"t","textPerLine":40}"#
    );
}

#[test]
fn should_validate_an_imported_type_as_its_schema_declares_it() {
    let mut reader = JsonReader::new(br#"{"limits":{"textPerLine":0}}"#).with_validation(true);
    let failure = panel::Panel::decode_with_validation(&mut reader, &Validation::Any)
        .expect_err("text_per_line is at least 1");

    assert!(failure.to_string().contains("textPerLine"), "{failure}");
}
