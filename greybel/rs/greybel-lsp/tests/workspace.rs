use greybel_lsp::types::{self as lsp, Request as _};
use greybel_lsp::{FileRead, FileSearch};
use serde_json::json;

use crate::support::{
    Client, LIBRARY, MAIN, MODULE_ENTRY, MODULE_LIBRARY, create_client_with_deferred_reads,
    create_client_without_library, create_project, create_uri,
};

#[test]
fn should_read_includes_through_the_client() {
    let mut client = create_project();

    client.requests.clear();
    client.open("main.src", MAIN);
    assert!(
        client.collect_codes("main.src").is_empty(),
        "{:?}",
        client.collect_codes("main.src")
    );
}

#[test]
fn should_share_one_read_between_the_scan_and_an_include() {
    let mut client = create_client_with_deferred_reads();

    client.open("main.src", MAIN);
    assert_eq!(
        client.pending_requests.len(),
        1,
        "the workspace scan and the include share one read"
    );
    assert!(
        !client.published_uris.contains(&create_uri("main.src")),
        "no diagnostics while the include is loading"
    );
}

#[test]
fn should_report_a_missing_include_on_open() {
    let mut client = Client::start(&[]);

    client.open("main.src", MAIN);
    assert_eq!(
        client.collect_codes("main.src"),
        ["missing-import", "unresolved-reference"]
    );
}

#[test]
fn should_read_a_missing_include_only_once() {
    let mut client = create_client_without_library();

    client.change(
        "main.src",
        2,
        &json!([{ "text": format!("{MAIN}print 1\n") }]),
    );
    client.change("main.src", 3, &json!([{ "text": MAIN }]));

    let reads = client
        .requests
        .iter()
        .filter(|method| *method == FileRead::METHOD.as_str())
        .count();

    assert_eq!(
        reads, 1,
        "the workspace remembers that the include is missing"
    );
}

#[test]
fn should_resolve_an_include_of_a_file_created_later() {
    let mut client = create_client_without_library();

    client
        .files
        .insert(create_uri("lib/greet.src"), LIBRARY.to_owned());
    client.notify_value(
        "workspace/didChangeWatchedFiles",
        json!({ "changes": [{ "uri": create_uri("lib/greet.src"), "type": 1 }] }),
    );
    assert!(
        client.collect_codes("main.src").is_empty(),
        "{:?}",
        client.collect_codes("main.src")
    );
}

#[test]
fn should_report_an_unresolved_reference_to_another_file() {
    let mut client = create_project();

    client.open("other.src", "print greet(\"x\")\n");
    assert_eq!(client.collect_codes("other.src"), ["unresolved-reference"]);
}

#[test]
fn should_publish_a_module_top_level_name_read_from_a_nested_function() {
    let mut client = Client::with_settings(
        &[("main.src", MODULE_ENTRY), ("lib.src", MODULE_LIBRARY)],
        json!({}),
    );

    client.open("lib.src", MODULE_LIBRARY);

    assert_eq!(client.collect_codes("lib.src"), ["module-top-level-read"]);
}

#[test]
fn should_check_a_library_of_a_root_file_inside_it() {
    let mut client = Client::with_settings(
        &[
            ("main.src", "#include \"a.src\"\n#include \"b.src\"\n"),
            ("a.src", "helper = function(x)\n  return x\nend function\n"),
            ("b.src", "print helper(1)\n"),
        ],
        json!({}),
    );

    client.open("b.src", "print helper(1)\n");

    assert!(
        client.collect_codes("b.src").is_empty(),
        "{:?}",
        client.diagnostics
    );
}

#[test]
fn should_read_a_created_file_without_searching_the_workspace_again() {
    let mut client = create_project();

    client
        .files
        .insert(create_uri("tools/new.src"), "x = 1\n".to_owned());
    client.requests.clear();
    client.notify_value(
        "workspace/didChangeWatchedFiles",
        json!({ "changes": [{ "uri": create_uri("tools/new.src"), "type": 1 }] }),
    );

    assert_eq!(client.requests, [FileRead::METHOD.as_str()]);
}

#[test]
fn should_ignore_created_paths_in_excluded_folders() {
    let mut client = create_project();

    client.requests.clear();
    client.notify_value(
        "workspace/didChangeWatchedFiles",
        json!({ "changes": [
            { "uri": create_uri("node_modules/lib.src"), "type": 1 },
            { "uri": create_uri("node_modules/pkg"), "type": 1 },
            { "uri": create_uri(".git/hooks/x.src"), "type": 1 }
        ] }),
    );

    assert!(client.requests.is_empty(), "{:?}", client.requests);
}

#[test]
fn should_search_a_created_folder_for_its_files() {
    let mut client = create_project();

    client
        .files
        .insert(create_uri("tools/moved/a.src"), "x = 1\n".to_owned());
    client
        .files
        .insert(create_uri("tools/moved/notes.txt"), String::new());
    client.requests.clear();
    client.notify_value(
        "workspace/didChangeWatchedFiles",
        json!({ "changes": [{ "uri": create_uri("tools/moved"), "type": 1 }] }),
    );

    assert_eq!(
        client.file_searches.last().map(String::as_str),
        Some("tools/moved/**/*.{src,gs,ms}")
    );
    assert_eq!(
        client.requests,
        [FileSearch::METHOD.as_str(), FileRead::METHOD.as_str()]
    );
}

#[test]
fn should_drop_the_files_of_a_deleted_folder() {
    let mut client = create_project();

    client.open("main.src", MAIN);
    client.files.remove(&create_uri("lib/greet.src"));
    client.notify_value(
        "workspace/didChangeWatchedFiles",
        json!({ "changes": [{ "uri": create_uri("lib"), "type": 3 }] }),
    );

    assert_eq!(
        client.collect_codes("main.src"),
        ["missing-import", "unresolved-reference"]
    );
}

#[test]
fn should_register_a_watcher_for_the_file_pattern_and_replace_it_when_it_changes() {
    let mut client = Client::new(&[]);

    client.watcher_registration = true;
    client.initialize();
    client.notify_value(
        "workspace/didChangeConfiguration",
        json!({ "settings": { "greybel": { "source": { "extensions": ["src"] } } } }),
    );

    let watcher = json!({
        "id": "greybel-file-watcher",
        "method": "workspace/didChangeWatchedFiles",
    });
    let create_registration = |glob: &str| {
        json!({ "registrations": [{
            "id": "greybel-file-watcher",
            "method": "workspace/didChangeWatchedFiles",
            "registerOptions": { "watchers": [
                { "globPattern": glob, "kind": 2 },
                { "globPattern": "**/*", "kind": 5 },
                { "globPattern": "**/greybel.json", "kind": 2 }
            ] }
        }] })
    };

    assert_eq!(
        client.registrations,
        [
            (
                "client/registerCapability".to_owned(),
                create_registration("**/*.{src,gs,ms}")
            ),
            (
                "client/unregisterCapability".to_owned(),
                json!({ "unregisterations": [watcher] })
            ),
            (
                "client/registerCapability".to_owned(),
                create_registration("**/*.src")
            ),
        ]
    );
}

#[test]
fn should_register_no_watcher_without_dynamic_registration() {
    let client = create_project();

    assert!(
        client.registrations.is_empty(),
        "{:?}",
        client.registrations
    );
}

#[test]
fn should_ignore_a_change_to_a_file_outside_the_workspace_files() {
    let mut client = create_project();

    client.requests.clear();
    client.notify_value(
        "workspace/didChangeWatchedFiles",
        json!({ "changes": [{ "uri": create_uri("notes.txt"), "type": 2 }] }),
    );

    assert!(client.requests.is_empty(), "{:?}", client.requests);
}

#[test]
fn should_search_a_created_folder_named_like_a_script() {
    let folder =
        std::env::temp_dir().join(format!("greybel-lsp-script-folder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    std::fs::create_dir_all(folder.join("lib.src")).expect("creates the folders");

    let mut client = Client::with_local_folder(&folder);

    std::fs::write(
        folder.join("lib.src/a.src"),
        "moved_helper = function\nend function\n",
    )
    .expect("writes");
    client.notify_value(
        "workspace/didChangeWatchedFiles",
        json!({ "changes": [{ "uri": format!("{}/lib.src", client.root), "type": 1 }] }),
    );

    let symbols = client
        .request_value(
            lsp::WorkspaceSymbolRequest::METHOD.as_str(),
            json!({ "query": "moved_helper" }),
        )
        .expect("symbols");

    std::fs::remove_dir_all(&folder).expect("removes the folders");

    assert_eq!(
        symbols[0]["location"]["uri"],
        format!("{}/lib.src/a.src", client.root)
    );
}
