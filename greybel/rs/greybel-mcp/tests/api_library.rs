use serde_json::json;

use crate::support::{Client, create_options, run};

#[test]
fn should_find_and_read_greybel_library_modules_in_the_api_reference() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (matches, _) = client
            .call("api_search", json!({ "query": "gfx.columns" }))
            .await;
        let (function, is_function_error) = client
            .call("api_reference", json!({ "name": "gfx.columns" }))
            .await;
        let (page, is_page_error) = client
            .call("api_reference", json!({ "name": "greybel:terminal" }))
            .await;
        let (codec, _) = client.call("api_search", json!({ "query": "codec" })).await;

        assert_eq!(
            matches,
            "No type or member is named `gfx.columns`; these names contain it:\ngreybel:canvas.columns\n"
        );
        assert!(!is_function_error, "{function}");
        assert!(
            function.starts_with(
                "## `gfx.columns(canvas: number, image: number, columns: list<CanvasColumn> | list<string>): null`"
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
