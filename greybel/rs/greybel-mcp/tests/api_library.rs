use serde_json::json;

use crate::support::{Client, create_options, run};

#[test]
fn should_find_and_read_greybel_library_modules_in_the_api_reference() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (matches, _) = client
            .call("api_search", json!({ "query": "Canvas.columns" }))
            .await;
        let (function, is_function_error) = client
            .call("api_reference", json!({ "name": "gfx.Canvas.columns" }))
            .await;
        let (page, is_page_error) = client
            .call("api_reference", json!({ "name": "greybel:terminal" }))
            .await;
        let (codec, _) = client.call("api_search", json!({ "query": "codec" })).await;

        assert_eq!(matches, "Canvas.columns\n");
        assert!(!is_function_error, "{function}");
        assert!(
            function.starts_with(
                "## `Canvas.columns(image: Image, columns: list<CanvasColumn>): null`"
            ),
            "{function}"
        );
        assert!(!is_page_error, "{page}");
        assert!(page.starts_with("# greybel:terminal\n"), "{page}");
        assert!(
            page.contains("## `term.size(): TerminalSize | null`"),
            "{page}"
        );
        assert!(
            page.contains("# TerminalSize\n") && page.contains("Pixels."),
            "{page}"
        );
        assert_eq!(codec, "No API types or members match.");
    });
}
