use greybel_lsp::{ImportSearch, types as lsp};
use serde_json::{Value, json};

use crate::support::{Client, create_uri};

fn notify_manifest_change(client: &mut Client, path: &str, kind: i32) {
    client.notify_value(
        "workspace/didChangeWatchedFiles",
        json!({ "changes": [{ "uri": create_uri(path), "type": kind }] }),
    );
}

fn definition_uri(client: &mut Client, path: &str, line: u32, character: u32) -> String {
    let definition = client
        .request::<lsp::DefinitionRequest>(Client::create_position_params(path, line, character));
    let Some(lsp::DefinitionResponse::Definition(lsp::Definition::LocationList(locations))) =
        definition
    else {
        panic!("a definition: {definition:?}, {:?}", client.diagnostics);
    };

    locations[0].uri.0.clone()
}

fn project_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("greybel.json", "{}"),
        ("lib/x.src", "root_value = 1\n"),
        ("main.src", "#include \"/lib/x.src\"\nprint root_value\n"),
        ("tools/greybel.json", "{}"),
        ("tools/lib/x.src", "tool_value = 1\n"),
        (
            "tools/main.src",
            "#include \"/lib/x.src\"\nprint tool_value\n",
        ),
    ]
}

#[test]
fn should_resolve_absolute_imports_from_each_project_folder() {
    let mut client = Client::start(&project_files());

    client.open("main.src", "#include \"/lib/x.src\"\nprint root_value\n");
    client.open(
        "tools/main.src",
        "#include \"/lib/x.src\"\nprint tool_value\n",
    );

    assert!(client.collect_codes("main.src").is_empty());
    assert!(
        client.collect_codes("tools/main.src").is_empty(),
        "{:?}",
        client.collect_codes("tools/main.src")
    );
    assert_eq!(
        definition_uri(&mut client, "main.src", 1, 6),
        create_uri("lib/x.src")
    );
    assert_eq!(
        definition_uri(&mut client, "tools/main.src", 1, 6),
        create_uri("tools/lib/x.src")
    );
}

#[test]
fn should_resolve_extensionless_imports_with_project_extensions() {
    let mut client = Client::start(&[
        ("greybel.json", "{\"extensions\":[\"src\"]}"),
        ("lib/x.src", "root_value = 1\n"),
        ("tools/greybel.json", "{\"extensions\":[\"tool\"]}"),
        ("tools/lib/x.tool", "tool_value = 1\n"),
    ]);

    client.open("tools/main.src", "#include \"/lib/x\"\nprint tool_value\n");

    assert!(client.collect_codes("tools/main.src").is_empty());
    assert_eq!(
        definition_uri(&mut client, "tools/main.src", 1, 6),
        create_uri("tools/lib/x.tool")
    );
}

#[test]
fn should_parse_with_each_projects_strict_mode() {
    let mut client = Client::start(&[
        ("greybel.json", "{}"),
        ("tools/greybel.json", "{\"strictMode\":true}"),
    ]);
    let source = "x = 0xFF\nprint x\n";

    client.open("main.src", source);
    client.open("tools/main.src", source);

    assert!(
        client.collect_codes("main.src").is_empty(),
        "{:?}",
        client.collect_codes("main.src")
    );
    assert!(!client.collect_codes("tools/main.src").is_empty());
}

#[test]
fn should_apply_each_projects_diagnostic_levels() {
    let mut client = Client::start(&[
        ("greybel.json", "{}"),
        (
            "tools/greybel.json",
            "{\"diagnostics\":{\"unresolved-reference\":\"off\"}}",
        ),
    ]);

    client.open("main.src", "print missing\n");
    client.open("tools/main.src", "print missing\n");

    assert_eq!(client.collect_codes("main.src"), ["unresolved-reference"]);
    assert!(client.collect_codes("tools/main.src").is_empty());
}

#[test]
fn should_update_projects_on_manifest_create_change_and_delete() {
    let mut client = Client::start(&[
        ("greybel.json", "{}"),
        ("lib/x.src", "root_value = 1\n"),
        ("tools/lib/x.src", "tool_value = 1\n"),
    ]);
    let root_source = "#include \"/lib/x.src\"\nprint root_value\n";
    let tool_source = "#include \"/lib/x.src\"\nprint tool_value\n";

    client.open("tools/main.src", root_source);
    assert!(client.collect_codes("tools/main.src").is_empty());

    client.files.insert(
        create_uri("tools/greybel.json"),
        "{\"diagnostics\":{\"unresolved-reference\":\"off\"}}".to_owned(),
    );
    notify_manifest_change(&mut client, "tools/greybel.json", 1);
    client.change("tools/main.src", 2, &json!([{ "text": tool_source }]));

    let imports = client.request::<ImportSearch>(json!({ "uri": create_uri("tools/main.src") }));

    assert_eq!(imports, [create_uri("tools/lib/x.src")]);
    assert_eq!(
        definition_uri(&mut client, "tools/main.src", 1, 6),
        create_uri("tools/lib/x.src")
    );
    assert!(client.collect_codes("tools/main.src").is_empty());

    client
        .files
        .insert(create_uri("tools/greybel.json"), "{}".to_owned());
    notify_manifest_change(&mut client, "tools/greybel.json", 2);
    assert!(client.collect_codes("tools/main.src").is_empty());
    assert_eq!(
        definition_uri(&mut client, "tools/main.src", 1, 6),
        create_uri("tools/lib/x.src")
    );

    client.files.remove(&create_uri("tools/greybel.json"));
    notify_manifest_change(&mut client, "tools/greybel.json", 3);
    client.change("tools/main.src", 3, &json!([{ "text": root_source }]));
    assert_eq!(
        definition_uri(&mut client, "tools/main.src", 1, 6),
        create_uri("lib/x.src")
    );
}

#[test]
fn should_use_client_settings_outside_every_project() {
    let mut client = Client::with_settings(
        &[
            ("tools/greybel.json", "{}"),
            ("main.src", "#include \"/lib/x\"\nprint tool_value\n"),
            ("lib/x.custom", "tool_value = 1\n"),
        ],
        json!({ "source": { "extensions": ["custom"] } }),
    );

    client.open("main.src", "#include \"/lib/x\"\nprint tool_value\n");

    assert!(client.collect_codes("main.src").is_empty());
    assert_eq!(
        definition_uri(&mut client, "main.src", 1, 6),
        create_uri("lib/x.custom")
    );
}

#[test]
fn should_report_an_invalid_manifest_and_use_its_last_valid_settings() {
    let mut client = Client::start(&[
        ("greybel.json", "{}"),
        (
            "tools/greybel.json",
            "{\"diagnostics\":{\"unresolved-reference\":\"off\"}}",
        ),
    ]);

    client.open("tools/main.src", "print missing\n");
    assert!(client.collect_codes("tools/main.src").is_empty());

    client.files.insert(
        create_uri("tools/greybel.json"),
        "{\"strictMode\":".to_owned(),
    );
    notify_manifest_change(&mut client, "tools/greybel.json", 2);

    assert!(client.collect_codes("tools/main.src").is_empty());
    assert_eq!(client.messages.len(), 1);
    assert!(client.messages[0].contains("greybel-lsp ignores"));
}

#[test]
fn should_use_project_format_settings() {
    let mut client = Client::start(&[
        (
            "greybel.json",
            "{\"format\":{\"indentation\":\"Whitespace\",\"indentationSpaces\":2}}",
        ),
        (
            "tools/greybel.json",
            "{\"format\":{\"indentation\":\"Tab\"}}",
        ),
    ]);

    client.open("main.src", "if true then\nprint 1\nend if\n");
    client.open("tools/main.src", "if true then\nprint 1\nend if\n");

    let format = |client: &mut Client, path: &str| -> Vec<Value> {
        let edits = client
            .request::<lsp::DocumentFormattingRequest>(json!({
                "textDocument": { "uri": create_uri(path) },
                "options": { "tabSize": 4, "insertSpaces": true }
            }))
            .expect("format edits");

        edits.into_iter().map(|edit| edit.new_text.into()).collect()
    };
    let root = format(&mut client, "main.src");
    let tools = format(&mut client, "tools/main.src");

    assert!(root[0].as_str().expect("text").contains("\n  print 1"));
    assert!(tools[0].as_str().expect("text").contains("\n\tprint 1"));
}

#[test]
fn should_analyse_with_the_project_build_variables() {
    let source = "#if DEBUG\ndebug_value = 1\n#else\nrelease_value = 1\n#endif\nprint #envar ASSET_FOLDER\nprint #envar MISSING\n";
    let mut client = Client::start(&[
        (
            "greybel.json",
            "{\"build\":{\"assets\":{\"files\":[\"data/*.txt\"]}}}",
        ),
        (".env", "DEBUG=1\n"),
        ("main.src", source),
    ]);

    client.open("main.src", source);

    let hover = client
        .request::<lsp::HoverRequest>(Client::create_position_params("main.src", 5, 15))
        .expect("a hover");

    assert!(
        format!("{hover:?}").contains("#envar ASSET_FOLDER = \\\"/root/assets/\\\""),
        "{hover:?}"
    );
    assert_eq!(
        client.collect_codes("main.src"),
        ["inactive-code", "unknown-envar"]
    );

    client
        .files
        .insert(create_uri(".env"), "DEBUG=0\n".to_owned());
    notify_manifest_change(&mut client, ".env", 2);
    client.change("main.src", 2, &json!([{ "text": source }]));

    let diagnostics = client
        .diagnostics
        .get(&create_uri("main.src"))
        .cloned()
        .unwrap_or_default();
    let inactive_lines: Vec<u32> = diagnostics
        .iter()
        .filter(|diagnostic| format!("{:?}", diagnostic.message).contains("Inactive"))
        .map(|diagnostic| diagnostic.range.start.line)
        .collect();

    assert_eq!(inactive_lines, [0]);
}

#[test]
fn should_type_check_a_generated_pack_module_without_diagnostics() {
    let module = "// Generated by greybel pack from build.pack \"art.pak\"; edit greybel.json instead.\n#import scene from \"greybel:scene\"\n\nexport const FILES = [\n\t#envar ASSET_FOLDER + \"art.pak\",\n\t#envar ASSET_FOLDER + \"art.2.pak\",\n]\nexport const PALETTE = [\"ff0000\"]\nexport const PACK = scene.ImagePack.create(FILES, [\n\t[64, 64],\n\t[64, 128, 32, 120],\n])\nexport const IMAGES = {\n\t\"art/a.png\": PACK.images[0],\n\t\"art/b.png\": PACK.images[1],\n}\n";
    let source = "#import scene from \"greybel:scene\"\n#import art from \"art.src\"\nfiles = art.FILES\nview = scene.Scene.create(0, 0, 64, 64)\nview.add_sprite(art.IMAGES[\"art/a.png\"], 0, 0)\nprint files[0] + art.IMAGES[\"art/b.png\"].height\n";
    let mut client = Client::start(&[
        (
            "greybel.json",
            "{\"build\":{\"pack\":[{\"files\":[\"art/*.png\"],\"palette\":\"palette.txt\",\"output\":\"art.pak\",\"module\":\"art.src\"}]}}",
        ),
        ("art.src", module),
        ("main.src", source),
    ]);

    client.open("art.src", module);
    client.open("main.src", source);

    assert_eq!(client.collect_codes("art.src"), Vec::<String>::new());
    assert_eq!(client.collect_codes("main.src"), Vec::<String>::new());
}
