//! The declarations of major 2 of `typedef/fixtures/migration` with every codec, and with the JSON codec only.

use std::collections::BTreeMap;

pub mod both {
    typecast_macros::include_schema!(
        "$TYPEDEF/fixtures/migration",
        major = 2,
        codecs = [binary, json, termbase]
    );
}

pub mod json {
    typecast_macros::include_schema!("$TYPEDEF/fixtures/migration", major = 2, codecs = [json]);
}

pub fn create_daemon() -> both::Daemon {
    both::Daemon {
        seed: "test".to_owned(),
        daemon_port: 41741,
        idle_timeout: 600,
        limits: both::Limits {
            text_per_line: 256,
            tags_per_line: None,
        },
        channels: vec![both::Channel::Journal, both::Channel::Remote],
        aliases: BTreeMap::from([("ls".to_owned(), "dir".to_owned())]),
        output: Some(both::Output::Append {
            path: "/var/log".to_owned(),
            append: true,
        }),
        history: None,
    }
}
