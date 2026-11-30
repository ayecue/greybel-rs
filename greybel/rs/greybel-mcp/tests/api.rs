use serde_json::json;

use crate::support::{Client, create_options, run};

#[test]
fn should_read_the_api_reference() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (matches, _) = client
            .call("api_search", json!({ "query": "shell.host" }))
            .await;
        let (member, _) = client
            .call("api_reference", json!({ "name": "shell.host_computer" }))
            .await;
        let (section, _) = client
            .call("api_reference", json!({ "name": "shell" }))
            .await;
        let (global_text, is_global_error) = client
            .call("api_reference", json!({ "name": "poll_input" }))
            .await;
        let (ambiguous_text, is_ambiguous_error) = client
            .call("api_reference", json!({ "name": "path" }))
            .await;
        let (error, is_error) = client
            .call("api_reference", json!({ "name": "shel" }))
            .await;
        let (member_error, is_member_error) = client
            .call("api_reference", json!({ "name": "general.atan2" }))
            .await;

        assert!(
            matches.lines().any(|line| line == "shell.host_computer"),
            "{matches}"
        );
        assert!(
            member.starts_with("## `shell.host_computer(): computer`"),
            "{member}"
        );
        assert!(section.starts_with("# shell\n"), "{section}");
        assert!(!is_global_error, "{global_text}");
        assert!(
            global_text.starts_with("## `general.poll_input(): string`"),
            "{global_text}"
        );
        assert!(is_ambiguous_error, "{ambiguous_text}");
        assert!(
            ambiguous_text.contains("Did you mean one of"),
            "{ambiguous_text}"
        );
        assert!(ambiguous_text.contains("file.path"), "{ambiguous_text}");
        assert!(is_error, "{error}");
        assert!(error.contains("Did you mean `shell`?"), "{error}");
        assert!(is_member_error, "{member_error}");
        assert_eq!(
            member_error,
            "\"general\" has no member \"atan2\". Did you mean `atan`?"
        );
    });
}

#[test]
fn should_rank_api_names_and_say_when_none_equals_the_query() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (min, _) = client.call("api_search", json!({ "query": "min" })).await;
        let (print, _) = client.call("api_search", json!({ "query": "print" })).await;

        assert!(
            min.starts_with("No type or member is named `min`; these names contain it:\n"),
            "{min}"
        );
        assert!(print.starts_with("general.print\n"), "{print}");
    });
}
