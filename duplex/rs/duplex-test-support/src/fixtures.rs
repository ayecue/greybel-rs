use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub struct Fixtures;

impl Fixtures {
    fn resolve_path() -> PathBuf {
        Path::new(env!("DUPLEX")).join("conformance/fixtures.json")
    }

    #[must_use]
    pub fn load_all() -> BTreeMap<String, String> {
        let text = std::fs::read_to_string(Self::resolve_path()).expect("the fixtures read");

        serde_json::from_str(&text).expect("the fixtures are a JSON object of strings")
    }

    #[must_use]
    pub fn get(name: &str) -> String {
        Self::load_all()
            .remove(name)
            .unwrap_or_else(|| panic!("a fixture `{name}`"))
    }

    pub fn check(name: &str, actual: &str) {
        let text = std::fs::read_to_string(Self::resolve_path()).expect("the fixtures read");
        let key = format!("\"{name}\": \"");
        let location = text.find(&key).map(|start| {
            let value_start = start + key.len();
            let end = value_start + text[value_start..].find('"').expect("a closed string");

            (value_start, end)
        });

        if std::env::var_os("UPDATE_FIXTURES").is_some() {
            let updated_text = match location {
                Some((value_start, end)) => {
                    format!("{}{actual}{}", &text[..value_start], &text[end..])
                }
                None => {
                    let last_quote = text.rfind('"').expect("a fixture") + 1;

                    format!(
                        "{},\n  \"{name}\": \"{actual}\"{}",
                        &text[..last_quote],
                        &text[last_quote..]
                    )
                }
            };

            std::fs::write(Self::resolve_path(), updated_text).expect("the fixtures write");

            return;
        }

        let expected = location.map(|(value_start, end)| &text[value_start..end]);

        assert_eq!(Some(actual), expected, "the fixture `{name}`");
    }
}
