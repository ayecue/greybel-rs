use serde_json::json;

use crate::support::{Client, create_options, run};

#[test]
fn should_report_variables_and_watch_values_at_each_stop() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "f = function(a)\n  b = a * 2\n  return b\nend function\nfor i in range(1,3)\n  x = f(i)\nend for\nprint(x)",
                    "breakpoints": [{ "line": 3 }, { "line": 6, "hit_condition": "often" }],
                    "watch": ["a + 100"],
                    "max_stops": 2,
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.starts_with("Breakpoint code.src:6 can't stop: "),
            "{text}"
        );
        assert!(
            text.contains("\nStop 1 at code.src:3:3 (breakpoint).\n  Calls: "),
            "{text}"
        );
        assert!(
            text.contains(
                "  Locals:\n    a = 1 (number)\n    b = 2 (number)\n  watch a + 100 = 101"
            ),
            "{text}"
        );
        assert!(text.contains("    a = 2 (number)"), "{text}");
        assert!(
            text.contains(
                "The breakpoints were removed after stop 2.\n\nThe program completed.\n\nTerminal:\n6"
            ),
            "{text}"
        );
    });
}
