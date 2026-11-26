use reman::config::Kind;
use reman::init::{InitOptions, KindPattern};

use super::Fixture;

pub fn create_workspace() -> Fixture {
    let fixture = Fixture::new();

    fixture
        .write_file(
            "rs/Cargo.toml",
            "[workspace]\nmembers = [\"*\"]\n\n[workspace.package]\nversion = \"0.1.0\"\n",
        )
        .write_crate("rs", "core", &[], None)
        .write_crate("rs", "cli", &["core"], None)
        .write_file("rs/cli/src/main.rs", "fn main() {}\n")
        .write_file(
            "rs/helpers/Cargo.toml",
            "[package]\nname = \"helpers\"\nversion = \"0.1.0\"\npublish = false\n",
        )
        .write_file("rs/helpers/src/lib.rs", "")
        .write_crate("rs", "fixtures", &[], None);

    fixture
}

pub fn create_options(dev: &[&str], kinds: &[(Kind, &str)]) -> InitOptions {
    let kind_pattern = |(kind, pattern): &(Kind, &str)| KindPattern {
        kind: *kind,
        pattern: (*pattern).to_owned(),
    };

    InitOptions {
        date: jiff::civil::date(2026, 1, 1),
        kinds: kinds.iter().map(kind_pattern).collect(),
        dev: dev.iter().map(|pattern| (*pattern).to_owned()).collect(),
    }
}
