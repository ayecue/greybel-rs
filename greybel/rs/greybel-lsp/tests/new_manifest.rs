use greybel_lsp::NewManifest;
use greybel_project::BaseManifest;
use serde_json::json;

use crate::support::Client;

#[test]
fn should_start_a_project_with_the_main_file_of_its_folder() {
    let mut client = Client::started(&[]);

    let result =
        client.request::<NewManifest>(json!({ "files": ["lib.src", "main.src", "notes.txt"] }));

    assert_eq!(result.entries, ["main.src"]);
    assert_eq!(
        result.text,
        BaseManifest::new(vec!["main.src".to_owned()]).text()
    );
}

#[test]
fn should_start_a_project_with_the_entries_given() {
    let mut client = Client::started(&[]);

    let result = client
        .request::<NewManifest>(json!({ "files": ["main.src"], "entries": ["tools/scan.src"] }));

    assert_eq!(result.entries, ["tools/scan.src"]);
}

#[test]
fn should_start_a_project_without_an_entry_when_none_is_clear() {
    let mut client = Client::started(&[]);

    let result = client.request::<NewManifest>(json!({ "files": ["a.src", "b.src"] }));

    assert!(result.entries.is_empty(), "{result:?}");
}
