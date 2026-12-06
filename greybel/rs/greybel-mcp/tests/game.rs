use serde_json::json;

use crate::support::Client;
use crate::support::game::run_with_game;

const SIZE_CODE: &str = "#import greybel from \"greybel:util\"\n#import term from \"greybel:terminal\"\ngreybel.init\nsize \
                         = term.size\ntext = term.text_size\nprint(\"size \" + size.width + \"x\" + size.height + \" text \" \
                         + text.width + \"x\" + text.height)";

#[test]
fn should_lay_out_an_in_game_terminal_at_the_window_size() {
    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let (size_run, is_size_run_error) = client
            .call(
                "run",
                json!({
                    "code": SIZE_CODE,
                    "in_game": true,
                    "window_width": 1400,
                    "window_height": 700,
                    "report": true,
                }),
            )
            .await;
        let (default, is_default_error) = client
            .call("run", json!({ "code": SIZE_CODE, "in_game": true }))
            .await;
        let (cases, is_cases_error) = client
            .call(
                "run_tests",
                json!({
                    "code": SIZE_CODE,
                    "in_game": true,
                    "window_width": 1200,
                    "cases": [
                        { "contains": ["size 1200x600 text 1200x600"] },
                        { "window_width": 800, "contains": ["size 800x600 text 800x600"] },
                    ],
                }),
            )
            .await;

        assert!(!is_size_run_error, "{size_run}");
        assert!(
            size_run.contains("size 1400x700 text 1400x700"),
            "{size_run}"
        );
        assert!(
            size_run.contains("Report laid out in Grey Hack's terminal of 1400 × 700 px"),
            "{size_run}"
        );
        assert!(!is_default_error, "{default}");
        assert!(default.contains("size 1000x600 text 1000x600"), "{default}");
        assert!(!is_cases_error, "{cases}");
        assert!(cases.starts_with("2 of 2 cases passed."), "{cases}");
    });
}
