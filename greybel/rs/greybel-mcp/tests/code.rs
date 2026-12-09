use std::path::Path;

use serde_json::json;

use crate::support::code::{LIB, create_project, create_project_from_files, format_path};
use crate::support::{Client, create_options, run};

#[test]
fn should_list_the_symbols_of_a_file_as_a_tree() {
    let folder = create_project("symbols");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (symbols, is_error) = client
            .call(
                "document_symbols",
                json!({ "path": format_path(&folder, "lib.src") }),
            )
            .await;

        assert!(!is_error, "{symbols}");
        assert!(symbols.starts_with("variable App"), "{symbols}");
        assert!(symbols.contains("\n  property utils"), "{symbols}");
        assert!(
            symbols.contains("\n    function format: function(value: string): string  (lines 6-8)"),
            "{symbols}"
        );
    });
}

#[test]
fn should_find_symbols_by_part_of_their_name_path() {
    let folder = create_project("find");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (symbol_text, _) = client
            .call(
                "find_symbol",
                json!({ "query": "utils.form", "path": folder.display().to_string(), "include_code": true }),
            )
            .await;
        let (no_match_text, _) = client
            .call(
                "find_symbol",
                json!({ "query": "nothing", "path": folder.display().to_string() }),
            )
            .await;

        assert!(
            symbol_text
                .starts_with("function App.utils.format: function(value: string): string at "),
            "{symbol_text}"
        );
        assert!(symbol_text.contains("lib.src:6:"), "{symbol_text}");
        assert!(
            symbol_text.contains("\n  Wraps a value in brackets.\n"),
            "{symbol_text}"
        );
        assert!(
            symbol_text.contains("return \"[\" + value + \"]\""),
            "{symbol_text}"
        );
        assert_eq!(no_match_text, "No symbol matches \"nothing\".");
    });
}

#[test]
fn should_find_and_list_the_symbols_of_greybel_library_modules_with_their_code() {
    let folder = create_project("find");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (symbol_text, is_error) = client
            .call(
                "find_symbol",
                json!({ "query": "scene.palette", "path": folder.display().to_string(), "include_code": true }),
            )
            .await;
        let (symbols, is_symbols_error) = client
            .call("document_symbols", json!({ "path": "greybel:scene" }))
            .await;
        let (module_text, is_module_error) = client
            .call(
                "find_symbol",
                json!({ "query": "columns", "path": "greybel:scene" }),
            )
            .await;

        assert!(!is_error, "{symbol_text}");
        assert!(symbol_text.contains("scene.palette"), "{symbol_text}");
        assert!(symbol_text.contains("greybel:scene:"), "{symbol_text}");
        assert!(
            symbol_text.contains("queue.add(encode_palette(first, values))"),
            "{symbol_text}"
        );
        assert!(!is_symbols_error, "{symbols}");
        assert!(symbols.contains("columns"), "{symbols}");
        assert!(!is_module_error, "{module_text}");
        assert!(module_text.contains("scene.Image.columns"), "{module_text}");
        assert!(!module_text.contains("termbase"), "{module_text}");

        let (codec_text, is_codec_error) = client
            .call("document_symbols", json!({ "path": "greybel:termbase" }))
            .await;

        assert!(is_codec_error, "{codec_text}");
        assert!(
            codec_text.contains("greybel:termbase is internal to Greybel's library modules"),
            "{codec_text}"
        );
    });
}

#[test]
fn should_find_symbols_in_the_request_file_imports() {
    let folder = create_project("find-imports");
    let main = format_path(&folder, "main.src");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "find_symbol",
                json!({ "query": "App.utils.format", "path": main }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.starts_with("function App.utils.format:"), "{text}");
        assert!(text.contains("lib.src:6:"), "{text}");
    });
}

#[test]
fn should_find_references_describe_and_list_calls_by_symbol_name() {
    let folder = create_project("navigate");
    let main = format_path(&folder, "main.src");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let target = json!({ "symbol": "App.utils.format", "path": folder.display().to_string() });
        let (references, _) = client.call("find_references", target.clone()).await;
        let (description, _) = client.call("describe", target.clone()).await;
        let (callers, _) = client
            .call(
                "call_hierarchy",
                json!({ "symbol": "format", "path": folder.display().to_string(), "direction": "callers" }),
            )
            .await;
        let (callees, _) = client
            .call(
                "call_hierarchy",
                json!({ "path": main, "line": 2, "column": 1, "direction": "callees" }),
            )
            .await;

        assert!(references.contains("main.src:3:"), "{references}");
        assert!(
            references.contains(": return App.utils.format(\"hi \" + name)"),
            "{references}"
        );
        assert!(
            description.contains("Wraps a value in brackets."),
            "{description}"
        );
        assert!(description.contains("Defined at:\n"), "{description}");
        assert!(
            callers.contains("Called by:\n  function greet at "),
            "{callers}"
        );
        assert!(
            callees.contains("Calls:\n  function App.utils.format at "),
            "{callees}"
        );
    });
}

#[test]
fn should_find_references_through_the_request_file_includes() {
    let folder = create_project_from_files(
        "include-references",
        &[
            ("main.src", "#include \"sprites.src\"\nmarkDirty(1, 2)\n"),
            (
                "sprites.src",
                "markDirty = function(a, b)\n\treturn a + b\nend function\nmarkDirty(3, 4)\n",
            ),
        ],
    );

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (references, is_error) = client
            .call(
                "find_references",
                json!({ "symbol": "markDirty", "path": format_path(&folder, "main.src") }),
            )
            .await;

        assert!(!is_error, "{references}");
        assert!(references.contains("main.src:2:"), "{references}");
        assert!(references.contains("sprites.src:4:"), "{references}");
    });
}

#[test]
fn should_ask_for_the_full_name_of_an_ambiguous_symbol() {
    let folder = create_project("ambiguous");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (error, is_error) = client
            .call(
                "describe",
                json!({ "symbol": "x", "path": folder.display().to_string() }),
            )
            .await;
        let (local_description, _) = client
            .call(
                "describe",
                json!({ "symbol": "second.x", "path": folder.display().to_string() }),
            )
            .await;

        assert!(is_error, "{error}");
        assert!(error.contains("first.x at "), "{error}");
        assert!(error.contains("second.x at "), "{error}");
        assert!(
            local_description.contains("main.src:10:"),
            "{local_description}"
        );
    });
}

#[test]
fn should_rename_a_symbol_in_every_file() {
    let folder = create_project("rename");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let create_rename_arguments = |dry_run: bool| {
            json!({
                "symbol": "App.utils.format",
                "path": folder.display().to_string(),
                "new_name": "wrap",
                "dry_run": dry_run
            })
        };
        let (preview, _) = client.call("rename", create_rename_arguments(true)).await;
        let unchanged_text = std::fs::read_to_string(folder.join("lib.src")).expect("reads");
        let (renamed_text, is_error) = client.call("rename", create_rename_arguments(false)).await;
        let (error, is_invalid_name) = client
            .call(
                "rename",
                json!({ "symbol": "greet", "path": folder.display().to_string(), "new_name": "not a name" }),
            )
            .await;

        assert!(
            preview.starts_with("Would rename 2 occurrences in 2 files:"),
            "{preview}"
        );
        assert_eq!(unchanged_text, LIB);
        assert!(!is_error, "{renamed_text}");
        assert!(
            std::fs::read_to_string(folder.join("lib.src"))
                .expect("reads")
                .contains("App.utils.wrap = function(value)")
        );
        assert!(
            std::fs::read_to_string(folder.join("main.src"))
                .expect("reads")
                .contains("return App.utils.wrap(\"hi \" + name)")
        );
        assert!(is_invalid_name, "{error}");
    });
}

#[test]
fn should_rename_an_exported_class_with_its_named_imports_uses_and_annotations() {
    let folder = create_project_from_files(
        "rename-import",
        &[
            ("greybel.json", r#"{ "entries": ["src/main.src"] }"#),
            ("src/lib/level.src", "export class Level\nend class\n"),
            (
                "src/main.src",
                "#import {Level} from \"lib/level.src\"\nstep = function(level: Level)\nend function\nlevel = Level.create\n",
            ),
        ],
    );
    let main = format_path(&folder, "src/main.src");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (references, _) = client
            .call(
                "find_references",
                json!({ "path": main, "line": 4, "column": 9 }),
            )
            .await;
        let (renamed_text, is_error) = client
            .call(
                "rename",
                json!({ "path": format_path(&folder, "src/lib/level.src"), "line": 1, "column": 14, "new_name": "Zone" }),
            )
            .await;

        assert!(references.starts_with("4 references:"), "{references}");
        assert!(references.contains("level.src:1:14"), "{references}");
        assert!(references.contains("main.src:2:24"), "{references}");
        assert!(!is_error, "{renamed_text}");
        assert!(
            renamed_text.starts_with("Renamed 4 occurrences in 2 files"),
            "{renamed_text}"
        );
        assert_eq!(
            std::fs::read_to_string(&main).expect("reads"),
            "#import {Zone} from \"lib/level.src\"\nstep = function(level: Zone)\nend function\nlevel = Zone.create\n"
        );
    });
}

#[test]
fn should_list_and_apply_quick_fixes() {
    let folder = create_project("fixes");
    let file = format_path(&folder, "main.src");

    std::fs::write(&file, "value = 1\nprint(valeu)\n").expect("writes");

    run(async {
        let mut client = Client::connect(create_options()).await;

        let (fixes, _) = client
            .call("quick_fixes", json!({ "path": file, "line": 2 }))
            .await;
        let number = fixes
            .lines()
            .find(|line| line.contains("Change to \"value\""))
            .and_then(|line| line.split('.').next())
            .unwrap_or_else(|| panic!("no fix to value:\n{fixes}"))
            .to_owned();
        let (apply_output, is_error) = client
            .call(
                "apply_fix",
                json!({ "path": file, "line": 2, "fix": number.parse::<u32>().expect("a number") }),
            )
            .await;

        assert!(!is_error, "{apply_output}");
        assert_eq!(
            std::fs::read_to_string(&file).expect("reads"),
            "value = 1\nprint(value)\n",
            "{fixes}\n{apply_output}"
        );
    });
}

#[test]
fn should_resolve_names_through_module_imports_and_skip_the_build_output() {
    let folder = create_project("modules");

    std::fs::write(
        folder.join("main.src"),
        "#import game from \"game.src\"\nupdate = function\n  game.shoot(1)\nend function\n",
    )
    .expect("writes");
    std::fs::write(
        folder.join("game.src"),
        "export shoot = function(x)\n  return x\nend function\n",
    )
    .expect("writes");
    std::fs::create_dir_all(folder.join("build")).expect("creates the folder");
    std::fs::write(
        folder.join("build/main.src"),
        "shoot = function(x)\nend function\n",
    )
    .expect("writes");

    let root = folder.display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;

        let (symbol_text, _) = client
            .call("find_symbol", json!({ "query": "shoot", "path": root }))
            .await;
        let (callers, is_error) = client
            .call(
                "call_hierarchy",
                json!({ "symbol": "game.shoot", "path": root, "direction": "callers" }),
            )
            .await;

        assert!(!symbol_text.contains("build"), "{symbol_text}");
        assert!(symbol_text.contains("game.src:1:8"), "{symbol_text}");
        assert!(!is_error, "{callers}");
        assert!(
            callers.contains("Called by:\n  function update at ")
                && callers.contains("main.src:3:8"),
            "{callers}"
        );
    });
}

#[test]
fn should_limit_find_symbol_to_a_folder_and_skip_folders_with_source_maps() {
    let folder = create_project_from_files(
        "symbol-folders",
        &[
            ("greybel.json", "{}"),
            (
                "src/main.src",
                "#import ray from \"ray.src\"\nframe = ray.cast(1)\n",
            ),
            (
                "src/ray.src",
                "cast = function(x)\n  return x\nend function\nmodule.exports = {\"cast\": @cast}\n",
            ),
            ("tools/frame_tool.src", "frame_count = 1\n"),
            ("build-tests/main.src", "frame_built = 1\n"),
            ("build-tests/.greybel-source-maps.json", "{}"),
        ],
    );
    let root = folder.display().to_string();
    let source = folder.join("src").display().to_string();
    let main = format_path(Path::new("src"), "main.src");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (in_source, _) = client
            .call("find_symbol", json!({ "query": "frame", "path": source }))
            .await;
        let (in_project, _) = client
            .call("find_symbol", json!({ "query": "frame", "path": root }))
            .await;
        let (references, _) = client
            .call(
                "find_references",
                json!({ "symbol": "cast", "path": folder.join("src/ray.src").display().to_string() }),
            )
            .await;

        assert!(
            in_source.contains(&main) && !in_source.contains("frame_tool"),
            "{in_source}"
        );
        assert!(
            in_project.contains("frame_tool") && !in_project.contains("frame_built"),
            "{in_project}"
        );
        assert!(references.contains(&format!("{main}:2:13")), "{references}");
    });
}
