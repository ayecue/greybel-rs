use std::borrow::Cow;

use duplex_test_support::binary::{decode, encode_bytes};
use greybel_io::{Echo, Key, Output};
use greybel_io_web::protocol::{OutputBatch, ReadKey, ReadLine};
use greybel_test_support::editor::io::print;

use crate::support::{keys, read_fixture};

#[test]
fn should_lay_out_the_messages_as_the_fixture() {
    let entries = [
        print("10%", true, false),
        print("20%", true, true),
        Output::Clear,
        print("name: ", false, false),
    ];
    let output = OutputBatch {
        entries: Cow::Borrowed(&entries),
        prints: None,
        replacement: None,
        work_microseconds: None,
    };
    let read_line = ReadLine {
        prompt: Cow::Borrowed("password: "),
        echo: Echo::Masked,
    };
    let read_key = ReadKey {
        prompt: Cow::Borrowed(""),
    };
    let encoded_messages = [
        encode_bytes(&output),
        encode_bytes(&read_line),
        encode_bytes(&read_key),
    ];

    assert_eq!(
        encoded_messages,
        [
            read_fixture(&["output"]),
            read_fixture(&["readLine"]),
            read_fixture(&["readKey"])
        ]
    );
}

#[test]
fn should_read_the_fixture_line_reply() {
    let line = decode::<String>(&read_fixture(&["line"]));

    assert_eq!(line, Ok("hunter2".to_owned()));
}

#[test]
fn should_read_the_fixture_key_replies() {
    let cases = keys();
    let decoded_keys: Vec<_> = cases
        .iter()
        .map(|(case, _)| decode::<Key>(&read_fixture(&["keys", case])))
        .collect();

    for ((case, key), decoded_key) in cases.into_iter().zip(decoded_keys) {
        assert_eq!(decoded_key, Ok(key), "{case}");
    }
}

#[test]
fn should_lay_out_keys_as_the_fixture_replies() {
    let cases = keys();
    let encoded_keys: Vec<_> = cases.iter().map(|(_, key)| encode_bytes(key)).collect();

    for ((case, _), encoded_key) in cases.into_iter().zip(encoded_keys) {
        assert_eq!(encoded_key, read_fixture(&["keys", case]), "{case}");
    }
}
