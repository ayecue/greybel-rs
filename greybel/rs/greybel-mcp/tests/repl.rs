//! Tests the REPL session tools.

use serde_json::json;

use crate::support::{Client, options, run};

#[test]
fn should_retain_variables_between_evaluations() {
    run(async {
        let mut client = Client::connect(options()).await;

        let (start, _) = client
            .call(
                "repl_start",
                json!({ "code": "count = 5\nprint(\"ready\")" }),
            )
            .await;
        let (value, _) = client
            .call(
                "repl_evaluate",
                json!({ "session": 1, "code": "count + 1" }),
            )
            .await;
        let (evaluation_result, _) = client
            .call(
                "repl_evaluate",
                json!({ "session": 1, "code": "name = user_input(\"Name: \")\nprint(name + count)", "input": ["Ada"] }),
            )
            .await;
        let (final_value, _) = client
            .call(
                "repl_evaluate",
                json!({ "session": 1, "code": "twice = count * 2\nif twice > 5 then\n  twice = twice + 1\nend if\ntwice * 2" }),
            )
            .await;
        let (end, _) = client.call("repl_end", json!({ "session": 1 })).await;
        let (after_end, failed) = client
            .call("repl_evaluate", json!({ "session": 1, "code": "count" }))
            .await;

        assert_eq!(
            (
                start.as_str(),
                value.as_str(),
                evaluation_result.as_str(),
                final_value.as_str(),
                end.as_str(),
                after_end.as_str(),
                failed
            ),
            (
                "Session 1 started.\n\nTerminal:\nready\n",
                "Value: 6 (number)",
                "Done.\n\nPrinted:\nName: Ada\nAda5\n",
                "Value: 22 (number)",
                "The session ended.\n\nTerminal:\nready\nName: Ada\nAda5\n",
                "There is no REPL session 1; start one with repl_start.",
                true
            )
        );
    });
}
