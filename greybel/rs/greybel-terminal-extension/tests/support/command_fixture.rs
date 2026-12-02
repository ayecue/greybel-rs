use std::path::Path;

use serde_json::Value;
use typecast_core::{Codec, Decode};
use typecast_json::Json;

pub struct CommandFixture {
    value: Value,
    is_stale: bool,
}

impl CommandFixture {
    const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/commands.json");

    pub fn read() -> Self {
        Self {
            value: serde_json::from_str(&std::fs::read_to_string(Self::PATH).expect("the fixture"))
                .expect("valid JSON"),
            is_stale: false,
        }
    }

    pub fn decode_json<T: Decode<Json>>(value: &Value) -> T {
        Json::from_bytes(value.to_string().as_bytes()).expect("a value of the schema")
    }

    pub fn batches(&self) -> &[Value] {
        self.value["batches"].as_array().expect("batches")
    }

    pub fn responses(&self) -> &[Value] {
        self.value["responses"].as_array().expect("responses")
    }

    pub fn invalid_lines(&self) -> &[Value] {
        self.value["invalid_lines"]
            .as_array()
            .expect("invalid lines")
    }

    pub fn non_command_lines(&self) -> Vec<&str> {
        self.value["not_lines"]
            .as_array()
            .expect("other lines")
            .iter()
            .map(|line| line.as_str().expect("a line"))
            .collect()
    }

    pub fn create_invalid_line(case: &Value) -> String {
        let body = case["text"].as_str().map_or_else(
            || {
                case["units"]
                    .as_array()
                    .expect("units")
                    .iter()
                    .map(|unit| {
                        char::from_u32(
                            0x4000 + u32::try_from(unit.as_u64().expect("a unit")).expect("small"),
                        )
                        .expect("a termbase character")
                    })
                    .collect()
            },
            str::to_owned,
        );

        format!("\u{1b}]gb;{body}\u{7}")
    }

    pub fn set_values(&mut self, section: &str, field: &str, values: Vec<Value>) {
        for (case, value) in self.value[section]
            .as_array_mut()
            .expect("a section")
            .iter_mut()
            .zip(values)
        {
            if case[field] != value {
                case[field] = value;
                self.is_stale = true;
            }
        }
    }

    pub fn verify(self) {
        if !self.is_stale {
            return;
        }

        if std::env::var_os("UPDATE_FIXTURES").is_some() {
            let text = serde_json::to_string_pretty(&self.value).expect("JSON");

            std::fs::write(Path::new(Self::PATH), text + "\n").expect("the fixture");

            return;
        }

        panic!("fixtures/commands.json has stale lines; run with UPDATE_FIXTURES=1");
    }
}
