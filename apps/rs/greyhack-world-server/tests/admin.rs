use std::process::{Command, Stdio};

use crate::support::{GameServerProcess, create_worlds_folder};

#[test]
fn should_list_and_delete_world_records() {
    let folder = create_worlds_folder("admin");
    let folder_text = folder.to_str().expect("a path");
    let server = GameServerProcess::start_with(
        &["--seed", "admin", "--worlds", folder_text],
        Stdio::inherit(),
    );
    let list = Command::new(env!("CARGO_BIN_EXE_greyhack-world-server"))
        .args(["worlds", "list", "--json", "--worlds", folder_text])
        .output()
        .expect("the list command runs");

    assert!(list.status.success(), "{list:?}");

    let entries: serde_json::Value =
        serde_json::from_slice(&list.stdout).expect("the world list is JSON");

    assert_eq!(entries.as_array().expect("an array").len(), 1);
    assert_eq!(entries[0]["seed"], "admin");
    assert_eq!(entries[0]["isReadable"], true, "{entries}");

    let busy = Command::new(env!("CARGO_BIN_EXE_greyhack-world-server"))
        .args([
            "worlds",
            "delete",
            "--seed",
            "admin",
            "--worlds",
            folder_text,
        ])
        .output()
        .expect("the delete command runs");

    assert!(!busy.status.success(), "{busy:?}");
    assert!(
        String::from_utf8_lossy(&busy.stderr).contains("another world server uses"),
        "{busy:?}"
    );
    drop(server);

    let delete_result = Command::new(env!("CARGO_BIN_EXE_greyhack-world-server"))
        .args([
            "worlds",
            "delete",
            "--seed",
            "admin",
            "--worlds",
            folder_text,
        ])
        .output()
        .expect("the delete command runs");

    assert!(delete_result.status.success(), "{delete_result:?}");

    let list = Command::new(env!("CARGO_BIN_EXE_greyhack-world-server"))
        .args(["worlds", "list", "--json", "--worlds", folder_text])
        .output()
        .expect("the list command runs");

    assert!(list.status.success(), "{list:?}");
    assert_eq!(String::from_utf8_lossy(&list.stdout).trim(), "[]");
}
