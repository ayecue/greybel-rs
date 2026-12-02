use greybel_mcp::ServerOptions;
use serde_json::json;

use crate::support::{Client, create_options, run};

#[test]
fn should_report_the_program_version() {
    run(async {
        let client = Client::connect(create_options()).await;

        assert_eq!(client.server_info["version"], "test-version");
    });
}

#[test]
fn should_list_the_game_tools_only_with_game_access() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let mut game_client = Client::connect(ServerOptions {
            allow_game: true,
            ..create_options()
        })
        .await;
        let names = client.list_tool_names().await;
        let game_names = game_client.list_tool_names().await;

        for name in [
            "api_reference",
            "api_search",
            "build",
            "call_hierarchy",
            "check",
            "describe",
            "document_symbols",
            "find_references",
            "find_symbol",
            "game_setup_status",
            "rename",
            "run",
            "transform",
        ] {
            assert!(names.iter().any(|candidate| candidate == name), "{names:?}");
        }

        for name in ["import_into_game", "game_setup"] {
            assert!(
                !names.iter().any(|candidate| candidate == name),
                "{names:?}"
            );
            assert!(
                game_names.iter().any(|candidate| candidate == name),
                "{game_names:?}"
            );
        }

        assert!(
            !names.iter().any(|name| name == "update_check"),
            "{names:?}"
        );
    });
}

#[test]
fn should_describe_every_field_of_every_tool() {
    run(async {
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            ..create_options()
        })
        .await;
        let mut undescribed_fields = Vec::new();

        for tool in client.list_tools().await {
            let name = tool["name"].as_str().expect("a name");
            let schema = &tool["inputSchema"];
            let nested_objects = schema["$defs"].as_object().into_iter().flatten();

            for (owner, object) in std::iter::once((name.to_owned(), schema)).chain(
                nested_objects.map(|(type_name, object)| (format!("{name}/{type_name}"), object)),
            ) {
                for (field, property) in object["properties"].as_object().into_iter().flatten() {
                    if property["description"].as_str().is_none_or(str::is_empty) {
                        undescribed_fields.push(format!("{owner}.{field}"));
                    }
                }
            }
        }

        assert!(undescribed_fields.is_empty(), "{undescribed_fields:?}");
    });
}

#[test]
fn should_explain_that_session_ids_are_numbers() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let result = client
            .exchange(
                "tools/call",
                json!({ "name": "session_wait", "arguments": { "session": "1" } }),
            )
            .await;

        let message = result["error"]["message"]
            .as_str()
            .or_else(|| result["result"]["content"][0]["text"].as_str())
            .unwrap_or_default();

        assert!(message.contains("session ids are numbers"), "{result}");
    });
}

#[test]
fn should_reject_arguments_the_tool_does_not_declare() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let top_level = client
            .exchange(
                "tools/call",
                json!({ "name": "api_search", "arguments": { "query": "print", "limt": 3 } }),
            )
            .await;
        let child_result = client
            .exchange(
                "tools/call",
                json!({ "name": "run", "arguments": { "code": "print 1", "keys": [{ "key": "w", "at_ms": 300 }] } }),
            )
            .await;
        let map = client
            .exchange(
                "tools/call",
                json!({ "name": "run", "arguments": { "code": "print 1", "variables": { "ANY": "1" } } }),
            )
            .await;

        assert_eq!(
            (
                top_level["error"]["message"].as_str(),
                child_result["error"]["message"].as_str(),
                map["error"].is_null()
            ),
            (
                Some("`limt` isn't a parameter; the tool takes `query`."),
                Some(
                    "`keys[0].at_ms` isn't a parameter; `keys[0]` takes `at_poll`, `at_seconds`, `duration_seconds`, `key`, `polls`, `repeat_seconds`, `until_seconds`."
                ),
                true
            )
        );
    });
}

#[test]
fn should_list_enum_values_where_a_field_uses_them() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let tools = client.list_tools().await;
        let run = tools
            .iter()
            .find(|tool| tool["name"] == "run")
            .expect("the run tool");
        let images = &run["inputSchema"]["properties"]["images"];
        let text = images.to_string();

        assert!(!text.contains("$ref"), "{images}");
        assert!(text.contains(r#""inline","saved""#), "{images}");
        assert!(text.contains("`saved`: Omits inline images."), "{images}");
        assert!(
            run["inputSchema"]["$defs"].get("ImageDetail").is_none(),
            "{}",
            run["inputSchema"]
        );
    });
}
