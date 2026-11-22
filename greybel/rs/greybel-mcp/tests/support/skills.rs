//! What the bundled skills mention, and what the server's tools and `greybel.json` define.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use greybel_mcp::ServerOptions;
use greybel_mcp::skills::SkillLibrary;
use serde_json::{Value, json};
use typedef_schema::{Name, Payload, Schema, TypeKind, VersionHistory};

use super::setup::StaticRelease;
use super::{Client, options};

/// Words in backticks of the skills that are neither tools, tool fields, their values, guide chapters nor
/// `greybel.json` keys: GreyScript API names, keywords and example names.
pub const SKILL_WORD_ALLOWLIST: &[&str] = &[
    "clear_screen",
    "const",
    "debugger",
    "device_ports",
    "exit",
    "general",
    "get_custom_object",
    "get_files",
    "get_folders",
    "get_lan_ip",
    "get_router",
    "get_shell",
    "gs",
    "import_code",
    "isa",
    "launch",
    "let",
    "ms",
    "null",
    "overflow",
    "poll_input",
    "port_info",
    "print",
    "shoot",
    "src",
    "switch",
    "test",
    "typeof",
    "user_input",
    "util",
    "w",
    "wait",
    "whois",
];

/// Every tool a server can offer: with game access and a release check.
pub async fn every_tool() -> Vec<Value> {
    let mut client = Client::connect(ServerOptions {
        allow_game: true,
        release_check: Some(Arc::new(StaticRelease {
            current: "1.0.0",
            newest: "1.0.0",
        })),
        ..options()
    })
    .await;

    client.tools().await
}

/// The text of every bundled file.
pub fn texts() -> impl Iterator<Item = &'static str> {
    SkillLibrary::SKILLS
        .iter()
        .flat_map(|skill| skill.files)
        .map(|file| file.text)
}

/// The lowercase words in backticks, such as `run` or `ingame_directory`.
pub fn backticked_words(text: &str) -> BTreeSet<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .filter(|word| {
            !word.is_empty()
                && word
                    .chars()
                    .next()
                    .is_some_and(|char| char.is_ascii_lowercase())
                && word
                    .chars()
                    .all(|char| char.is_ascii_lowercase() || char.is_ascii_digit() || char == '_')
        })
        .map(str::to_owned)
        .collect()
}

/// The property names and string constants of a JSON schema, at any depth.
/// The keys and values `greybel.json` has: the fields of `schemas/greybel`'s structs and the texts of its members and
/// variants.
pub fn manifest_words(words: &mut BTreeSet<String>) {
    let folder = Path::new(env!("SCHEMAS")).join("greybel");
    let history = VersionHistory::<Schema>::load(&folder).expect("schemas/greybel loads");
    let schema = &history.latest().expect("a version").definition;
    let field_keys = |fields: &[typedef_schema::Field]| {
        fields
            .iter()
            .map(|field| Name::of_snake(&field.name).to_camel())
            .collect::<Vec<_>>()
    };

    for declaration in schema.types() {
        match &declaration.kind {
            TypeKind::Struct { fields, .. } => words.extend(field_keys(fields.as_slice())),
            TypeKind::Enumeration(members) => words.extend(
                members
                    .iter()
                    .map(|member| declaration.to_item_text(&member.name)),
            ),
            TypeKind::Union(variants) => {
                for variant in variants {
                    words.insert(declaration.to_item_text(&variant.name));
                    if let Payload::Fields(fields) = &variant.payload {
                        words.extend(field_keys(fields.as_slice()));
                    }
                }
            }
        }
    }
}

pub fn schema_words(schema: &Value, words: &mut BTreeSet<String>) {
    match schema {
        Value::Object(fields) => {
            if let Some(Value::Object(properties)) = fields.get("properties") {
                words.extend(properties.keys().cloned());
            }

            for key in ["const", "enum"] {
                match fields.get(key) {
                    Some(Value::String(value)) => {
                        words.insert(value.clone());
                    }
                    Some(Value::Array(values)) => {
                        words.extend(values.iter().filter_map(Value::as_str).map(str::to_owned));
                    }
                    _ => {}
                }
            }

            for value in fields.values() {
                schema_words(value, words);
            }
        }
        Value::Array(values) => {
            for value in values {
                schema_words(value, words);
            }
        }
        _ => {}
    }
}

/// The JSON objects of the skills' ```json blocks.
pub fn json_examples() -> Vec<Value> {
    texts()
        .flat_map(|text| text.split("```json\n").skip(1))
        .map(|block| {
            let json = block.split("```").next().unwrap_or_default();

            serde_json::from_str(json).unwrap_or_else(|error| panic!("{error}: {json}"))
        })
        .collect()
}

/// The programs of the game queries reference's ```greyscript blocks.
pub fn game_queries() -> Vec<String> {
    let (_, file) = SkillLibrary::file_at("skill://greyhack-assistant/references/game-queries.md")
        .expect("the game queries");

    file.text
        .split("```greyscript\n")
        .skip(1)
        .map(|block| block.split("```").next().unwrap_or_default().to_owned())
        .collect()
}

/// The chapter ids of the scripting guide, from `guide_read` without a chapter.
pub async fn guide_chapter_ids() -> Vec<String> {
    let mut client = Client::connect(options()).await;
    let (text, _) = client.call("guide_read", json!({})).await;

    text.lines()
        .filter_map(|line| line.split_once(" (").map(|(id, _)| id.to_owned()))
        .collect()
}
