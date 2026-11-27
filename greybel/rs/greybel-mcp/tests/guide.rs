use serde_json::{Value, json};

use crate::support::{Client, create_options, run};

#[test]
fn should_list_every_chapter_of_guide_json() {
    let guide: Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ts/greybel-api-reference-web/guide/guide.json"
        ))
        .expect("guide.json"),
    )
    .expect("JSON");
    let chapters: Vec<String> = guide["chapters"]
        .as_array()
        .expect("chapters")
        .iter()
        .map(|file| {
            let file = file.as_str().expect("a file");

            file["chapters/".len()..file.len() - ".md".len()].to_owned()
        })
        .collect();

    run(async {
        let mut client = Client::connect(create_options()).await;

        let (contents, _) = client.call("guide_read", json!({})).await;

        let chapter_ids: Vec<&str> = contents
            .lines()
            .skip(1)
            .map(|line| line.split(' ').next().unwrap_or_default())
            .collect();

        assert_eq!(chapter_ids, chapters, "{contents}");
    });
}

#[test]
fn should_find_and_read_a_section() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (search_result, _) = client
            .call("guide_search", json!({ "query": "recursive base case" }))
            .await;
        let (section, _) = client
            .call(
                "guide_read",
                json!({ "chapter": "Functions", "section": "recursion" }),
            )
            .await;
        let (error, is_error) = client
            .call("guide_read", json!({ "chapter": "nothing" }))
            .await;

        assert!(
            search_result.starts_with("functions > Recursion: "),
            "{search_result}"
        );
        assert!(section.starts_with("## Recursion\n"), "{section}");
        assert!(!section.contains("## Nested functions"), "{section}");
        assert!(is_error, "{error}");
    });
}

#[test]
fn should_rank_sections_by_the_searched_words_they_contain() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (partial, _) = client
            .call(
                "guide_search",
                json!({ "query": "recursive base case zzzunknownword" }),
            )
            .await;
        let (nothing, _) = client
            .call("guide_search", json!({ "query": "zzzunknownword" }))
            .await;

        assert!(
            partial.starts_with(
                "No section contains every word; these contain the most.\nfunctions > Recursion: "
            ),
            "{partial}"
        );
        assert_eq!(
            nothing,
            "No guide section contains these words; try other words."
        );
    });
}
