//! Tests the bundled skills: their format, their links, the tools and fields they name, and how the server offers
//! them.

use std::collections::BTreeSet;
use std::path::Path;

use greybel_mcp::skills::{BundledSkill, SkillLibrary};
use serde_json::{Value, json};

use crate::support::skills::{
    SKILL_WORD_ALLOWLIST, backticked_words, every_tool, game_queries, guide_chapter_ids,
    json_examples, schema_words, texts,
};
use crate::support::{Client, options, run};

#[test]
fn should_bundle_valid_skills_named_after_their_folders() {
    let skills = SkillLibrary::mcp_skills();

    rmcp::model::validate_skills(&skills).expect("valid skills");

    for skill in SkillLibrary::SKILLS {
        let frontmatter = skill.frontmatter();
        let description = &frontmatter.description;

        assert_eq!(frontmatter.name, skill.name);
        assert!(frontmatter.is_generated(), "{}", skill.name);
        assert!(
            (1..=1024).contains(&description.chars().count()),
            "{}: {} characters",
            skill.name,
            description.chars().count()
        );
        assert!(
            !description.contains(": ") && !description.contains(" #"),
            "{}'s description must be a plain YAML scalar: {description}",
            skill.name
        );
        assert!(
            skill.manifest().text.lines().count() < 500,
            "{}",
            skill.name
        );
    }
}

#[test]
fn should_bundle_exactly_the_references_each_skill_links() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/references");
    let mut sources: BTreeSet<String> = std::fs::read_dir(folder)
        .expect("the references folder")
        .map(|entry| {
            format!(
                "references/{}",
                entry.expect("an entry").file_name().to_string_lossy()
            )
        })
        .collect();

    for skill in SkillLibrary::SKILLS {
        let linked: BTreeSet<&str> = skill
            .manifest()
            .text
            .split("](")
            .skip(1)
            .filter_map(|link| link.split(')').next())
            .collect();
        let bundled: BTreeSet<&str> = skill.files[1..].iter().map(|file| file.path).collect();

        assert_eq!(linked, bundled, "{}", skill.name);

        for path in bundled {
            sources.remove(path);
        }
    }

    assert!(sources.is_empty(), "references no skill links: {sources:?}");
}

#[test]
fn should_cover_every_tool_and_name_only_known_words() {
    run(async {
        let tools = every_tool().await;
        let names: BTreeSet<String> = tools
            .iter()
            .map(|tool| tool["name"].as_str().expect("a name").to_owned())
            .collect();
        let mentioned: BTreeSet<String> = texts().flat_map(backticked_words).collect();
        let mut known = names.clone();

        for tool in &tools {
            schema_words(&tool["inputSchema"], &mut known);
        }

        let manifest = serde_json::to_value(schemars::schema_for!(greybel_project::Manifest))
            .expect("the greybel.json schema");

        schema_words(&manifest, &mut known);
        known.extend(SKILL_WORD_ALLOWLIST.iter().map(|word| (*word).to_owned()));
        known.extend(guide_chapter_ids().await);

        let unmentioned: Vec<&String> = names.difference(&mentioned).collect();
        let unknown: Vec<&String> = mentioned.difference(&known).collect();

        assert!(
            unmentioned.is_empty(),
            "tools no skill mentions: {unmentioned:?}"
        );
        assert!(
            unknown.is_empty(),
            "words that name no tool, field or setting: {unknown:?}"
        );
    });
}

#[test]
fn should_use_valid_and_mandatory_fields_in_examples() {
    run(async {
        let tools = every_tool().await;

        for example in json_examples() {
            let fits = tools.iter().any(|tool| {
                let schema = &tool["inputSchema"];
                let properties = schema["properties"].as_object();
                let has_fields = example.as_object().is_some_and(|fields| {
                    fields.keys().all(|key| {
                        properties.is_some_and(|properties| properties.contains_key(key))
                    })
                });
                let has_required = schema["required"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .all(|field| example.get(field).is_some());

                has_fields && has_required
            });

            assert!(fits, "no tool takes {example}");
        }
    });
}

#[test]
fn should_offer_the_skills_through_mcp() {
    run(async {
        let mut client = Client::connect(options()).await;
        let listed = client.request("skills/list", json!({})).await;
        let uris: Vec<&str> = listed["skills"]
            .as_array()
            .expect("skills")
            .iter()
            .filter_map(|skill| skill["uri"].as_str())
            .collect();
        let coder = client
            .request(
                "skills/get",
                json!({ "uri": "skill://greyscript-coder/SKILL.md" }),
            )
            .await;
        let reference = client
            .request(
                "resources/read",
                json!({ "uri": "skill://greyscript-qa/references/testing.md" }),
            )
            .await;
        let resources = client.request("resources/list", json!({})).await;

        assert_eq!(
            uris,
            SkillLibrary::SKILLS
                .iter()
                .map(|skill| skill.uri(BundledSkill::MANIFEST))
                .collect::<Vec<_>>()
        );
        assert_eq!(coder["skill"]["frontmatter"]["name"], "greyscript-coder");
        assert_eq!(
            reference["contents"][0]["text"],
            SkillLibrary::file_at("skill://greyscript-qa/references/testing.md")
                .expect("the file")
                .1
                .text
        );
        assert_eq!(
            resources["resources"].as_array().map(Vec::len),
            Some(SkillLibrary::SKILLS.len())
        );
    });
}

#[test]
fn should_run_the_game_queries_in_the_simulated_world() {
    run(async {
        let mut client = Client::connect(options()).await;

        for query in game_queries() {
            let (text, _) = client.call("run", json!({ "code": query })).await;

            assert!(
                text.starts_with("The program completed.\n\nTerminal:\n")
                    && !text.contains("No router answers")
                    && !text.contains("can't be reached")
                    && !text.contains("There is no such"),
                "{query}\n{text}"
            );
        }
    });
}
