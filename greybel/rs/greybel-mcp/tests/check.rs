use serde_json::json;

use crate::support::{Client, create_options, run};

#[test]
fn should_check_code_for_problems() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (problems, _) = client
            .call("check", json!({ "code": "x = 1\nif x then" }))
            .await;
        let (no_problems_text, _) = client.call("check", json!({ "code": "x = 1" })).await;
        let (error, is_error) = client.call("check", json!({})).await;

        assert!(problems.starts_with("code.src:2:"), "{problems}");
        assert!(problems.contains(": error: "), "{problems}");
        assert_eq!(no_problems_text, "No problems found.");
        assert!(is_error, "{error}");
    });
}
