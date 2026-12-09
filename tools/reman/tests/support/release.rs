use reman::release::{Preparation, plan};
use reman::repository::Repository;

use super::Fixture;

pub fn create_diamond() -> Fixture {
    let fixture = Fixture::new();

    fixture
        .write_cargo_workspace("rs")
        .write_crate("rs", "core", &[], Some("library"))
        .write_crate("rs", "left", &["core"], Some("library"))
        .write_crate("rs", "right", &["core"], Some("library"))
        .write_crate("rs", "app", &["left", "right"], Some("app"))
        .write_release_record()
        .commit();

    fixture
}

pub fn create_plan(repository: &Repository) -> plan::Plan {
    Preparation::new(repository, jiff::civil::date(2026, 2, 2))
        .unwrap()
        .plan
}

pub fn format_versions(repository: &Repository, plan: &plan::Plan) -> Vec<String> {
    plan.releases
        .iter()
        .map(|release| {
            format!(
                "{} {} -> {}",
                repository.nodes[release.node].id, release.previous, release.version
            )
        })
        .collect()
}

pub fn apply(repository: &Repository) {
    Preparation::new(repository, jiff::civil::date(2026, 2, 2))
        .unwrap()
        .edits
        .apply()
        .unwrap();
}

pub const LOCK_FILE: &str = r#"
[languages.duplex]
lock = "printf '%s\n' {folders} > locked.txt"
"#;

/// Protocols `io`, whose newest version 1.1 is open, and `ping`, whose newest version is locked.
pub fn create_definitions(lock: &str) -> Fixture {
    let fixture = Fixture::new();

    fixture
        .write_file("reman.toml", &format!("{}{lock}", super::ROOT_FILE))
        .write_file(
            "protocols/reman.toml",
            "[workspace]\nlanguage = \"duplex\"\n",
        );

    for name in ["io", "ping"] {
        fixture
            .write_file(
                &format!("protocols/{name}/model.protocol"),
                "use core 1.0;\n",
            )
            .write_file(
                &format!("protocols/{name}/.history/1.notes"),
                "# 1.0\n\nno changes\n",
            )
            .write_file(
                &format!("protocols/{name}/reman.toml"),
                "[project]\nkind = \"library\"\n",
            )
            .write_file(
                &format!("protocols/{name}/CHANGELOG.md"),
                &format!("# {name}\n"),
            );
    }

    fixture
        .write_release_record()
        .commit()
        .write_file(
            "protocols/io/.history/1.notes",
            "# 1.0\n\nno changes\n\n# 1.1 (open)\n\nadds `Keys`\n",
        )
        .write_change_file("io", &[("io", "minor")], "Keys.")
        .write_change_file("ping", &[("ping", "patch")], "Ping.");

    fixture
}

pub fn prepare(repository: &Repository) -> anyhow::Result<Preparation> {
    Preparation::new(repository, jiff::civil::date(2026, 2, 2))
}

/// Schemas `alpha`, which imports `zeta`, and `zeta`, both new and open.
pub fn create_schemas() -> Fixture {
    let fixture = Fixture::new();

    fixture
        .write_file("reman.toml", &format!("{}{LOCK_FILE}", super::ROOT_FILE))
        .write_file(
            "schemas/reman.toml",
            "[workspace]\nlanguage = \"duplex\"\nprefix = \"schema\"\n",
        )
        .write_release_record()
        .commit();

    for (name, model) in [
        ("alpha", "// Settings.\n\nuse typedef 1.0;\nuse zeta;\n"),
        ("zeta", "use typedef 1.0;\n"),
    ] {
        fixture
            .write_file(&format!("schemas/{name}/model.schema"), model)
            .write_file(
                &format!("schemas/{name}/.history/1.notes"),
                "# 1.0 (open)\n",
            )
            .write_file(
                &format!("schemas/{name}/reman.toml"),
                "[project]\nkind = \"library\"\n",
            )
            .write_file(
                &format!("schemas/{name}/CHANGELOG.md"),
                &format!("# {name}\n"),
            )
            .write_change_file(name, &[(&format!("schema/{name}"), "patch")], "New.");
    }

    fixture
}
