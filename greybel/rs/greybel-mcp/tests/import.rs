use std::time::Duration;

use greybel_mcp::ServerOptions;
use serde_json::json;

use crate::support::code::{path, project};
use crate::support::{Client, options, run};

#[test]
fn should_end_an_import_with_a_progress_token() {
    let folder = project("import-progress");
    let port = std::net::TcpListener::bind(("127.0.0.1", 0))
        .and_then(|listener| listener.local_addr())
        .expect("a free port")
        .port();

    run(async {
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port,
            ..options()
        })
        .await;
        let call = client.call_with_progress(
            "import_into_game",
            json!({ "path": path(&folder, "main.src") }),
            1,
        );
        let (text, is_error) = tokio::time::timeout(Duration::from_secs(60), call)
            .await
            .expect("the import ends");

        assert!(is_error, "{text}");
    });
}
