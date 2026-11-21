//! Tests the server's advertised tool list.

use greybel_mcp::ServerOptions;

use crate::support::{Client, options, run};

#[test]
fn should_list_the_game_tools_only_when_allowed() {
    run(async {
        let mut client = Client::connect(options()).await;
        let mut game_client = Client::connect(ServerOptions {
            allow_game: true,
            ..options()
        })
        .await;
        let names = client.tool_names().await;
        let game_names = game_client.tool_names().await;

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
            ..options()
        })
        .await;
        let mut undescribed = Vec::new();

        for tool in client.tools().await {
            let name = tool["name"].as_str().expect("a name");
            let schema = &tool["inputSchema"];
            let nested = schema["$defs"].as_object().into_iter().flatten();

            for (owner, object) in std::iter::once((name.to_owned(), schema))
                .chain(nested.map(|(type_name, object)| (format!("{name}/{type_name}"), object)))
            {
                for (field, property) in object["properties"].as_object().into_iter().flatten() {
                    if property["description"].as_str().is_none_or(str::is_empty) {
                        undescribed.push(format!("{owner}.{field}"));
                    }
                }
            }
        }

        assert!(undescribed.is_empty(), "{undescribed:?}");
    });
}
