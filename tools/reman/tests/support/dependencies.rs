use super::Fixture;

const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";

/// A `Cargo.lock` with the path package `core` and registry packages `(name, version, dependencies)`.
pub fn lock_of(packages: &[(&str, &str, &[&str])]) -> String {
    let mut text = "version = 4\n\n[[package]]\nname = \"core\"\nversion = \"0.1.0\"\n".to_owned();

    for (name, version, dependencies) in packages {
        let dependencies: String = dependencies
            .iter()
            .map(|dependency| format!(" \"{dependency}\",\n"))
            .collect();

        text.push_str(&format!(
            "\n[[package]]\nname = \"{name}\"\nversion = \"{version}\"\nsource = \"{CRATES_IO}\"\n"
        ));

        if !dependencies.is_empty() {
            text.push_str(&format!("dependencies = [\n{dependencies}]\n"));
        }
    }

    text
}

/// Cargo workspaces `a` with the crate `core` and `b` with the crate `tool`, and their lock files `a_lock` and
/// `b_lock`.
pub fn two_workspaces(a_lock: &str, b_lock: &str) -> Fixture {
    let fixture = Fixture::new();

    fixture
        .cargo_workspace("a")
        .crate_("a", "core", &[], Some("library"))
        .file("a/Cargo.lock", a_lock)
        .cargo_workspace("b")
        .crate_("b", "tool", &[], Some("library"))
        .file("b/Cargo.lock", b_lock)
        .commit();

    fixture
}
