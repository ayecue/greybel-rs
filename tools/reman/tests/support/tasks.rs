use std::path::PathBuf;

use indexmap::IndexMap;
use reman::paths::PathExt;
use reman::repository::Repository;
use reman::tasks::{Mode, Selection, Step};

use super::Fixture;

const ROOT_TASKS: &str = r#"
[tasks.names]
suite = "lint"
run = "names"

[tasks.padding]
suite = "lint"
fix = "padding --fix"
after = ["rustfmt"]

[languages.rust]
select = { all = "--workspace", each = "-p {name}" }

[languages.rust.tasks.rustfmt]
suite = "lint"
run = "fmt {packages} --check"
fix = "fmt {packages}"
select = { all = "--all", each = "-p {name}" }

[languages.rust.tasks.unit]
suite = "unit"
run = "nextest {packages}"

[languages.rust.tasks.build]
suite = "build"
run = "build {packages}"
after = ["bindings"]

[languages.rust.tasks.bindings]
suite = "generate"
run = "bindings {packages}"
"#;

pub fn create_workspace() -> Fixture {
    let fixture = Fixture::new();

    fixture
        .write_file("reman.toml", &format!("{}{ROOT_TASKS}", super::ROOT_FILE))
        .write_cargo_workspace("rs")
        .write_crate("rs", "core", &[], Some("library"))
        .write_crate("rs", "other", &[], Some("library"))
        .write_crate("rs", "app", &["core"], None)
        .write_file("rs/app/reman.toml", "[project]\nkind = \"app\"\n\n[tasks.browser]\nsuite = \"unit\"\nrun = \"browser tests\"\n")
        .write_release_record()
        .commit();

    fixture
}

/// Workspace `a` needs `c`, and `b` and `c` need each other; `a` sorts first by path.
pub fn create_cyclic_workspaces() -> Fixture {
    let fixture = Fixture::new();

    fixture
        .write_file("reman.toml", &format!("{}{ROOT_TASKS}", super::ROOT_FILE))
        .write_cargo_workspace("a")
        .write_cargo_workspace("b")
        .write_cargo_workspace("c")
        .write_file(
            "a/app/Cargo.toml",
            "[package]\nname = \"app\"\nversion.workspace = true\nedition = \"2024\"\n\n[dependencies]\nlower = { path = \"../../c/lower\" }\n",
        )
        .write_file("a/app/src/lib.rs", "")
        .write_file(
            "b/upper/Cargo.toml",
            "[package]\nname = \"upper\"\nversion.workspace = true\nedition = \"2024\"\n\n[dependencies]\nlower = { path = \"../../c/lower\" }\n",
        )
        .write_file("b/upper/src/lib.rs", "")
        .write_file(
            "c/lower/Cargo.toml",
            "[package]\nname = \"lower\"\nversion.workspace = true\nedition = \"2024\"\n\n[dev-dependencies]\nupper = { path = \"../../b/upper\" }\n",
        )
        .write_file("c/lower/src/lib.rs", "")
        .write_release_record()
        .commit();

    fixture
}

pub fn create_step(label: &str, command: &str) -> Step {
    Step {
        label: label.to_owned(),
        command: command.to_owned(),
        cwd: PathBuf::new(),
        env: IndexMap::new(),
    }
}

pub fn select_commands(
    repository: &Repository,
    mode: Mode,
    suites: &[&str],
    changes: Option<&[&str]>,
) -> Vec<String> {
    let changes = changes.map(|names| {
        let changed_nodes = names.iter().map(|name| repository.resolve(name).unwrap());

        repository.collect_dependent_closure(
            changed_nodes,
            &[reman::language::Scope::Normal, reman::language::Scope::Dev],
        )
    });
    let suites = suites
        .iter()
        .map(|suite| (*suite).to_owned())
        .collect::<Vec<_>>();
    let selection = Selection {
        mode,
        suites: &suites,
        tasks: &[],
        languages: &[],
        coverage: changes.as_ref(),
    };

    selection
        .steps(repository)
        .unwrap()
        .into_iter()
        .map(|step| format!("{}: {}", step.cwd.to_slash(), step.command))
        .collect()
}
