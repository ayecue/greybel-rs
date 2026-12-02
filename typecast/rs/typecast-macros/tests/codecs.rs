use typecast_binary::Binary;
use typecast_core::Codec;
use typecast_json::Json;
use typecast_termbase::Termbase;

use crate::support::migration::{both, create_daemon, json};

#[test]
fn should_read_back_what_each_codec_writes() {
    let value = create_daemon();

    let decoded_daemons = [
        Binary::from_bytes::<both::Daemon>(&Binary::to_bytes(&value).expect("encodes"))
            .expect("decodes"),
        Json::from_bytes::<both::Daemon>(&Json::to_bytes(&value).expect("encodes"))
            .expect("decodes"),
        Termbase::from_bytes::<both::Daemon>(&Termbase::to_bytes(&value).expect("encodes"))
            .expect("decodes"),
    ];

    assert_eq!(decoded_daemons, [value.clone(), value.clone(), value]);
}

#[test]
fn should_write_the_same_json_with_and_without_the_binary_codec() {
    let text = Json::to_bytes(&create_daemon()).expect("encodes");

    let decoded_daemon: json::Daemon = Json::from_bytes(&text).expect("decodes");

    assert_eq!(Json::to_bytes(&decoded_daemon).expect("encodes"), text);
}
