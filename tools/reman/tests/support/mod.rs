pub mod check;
pub mod dependencies;
pub mod git;
pub mod init;
pub mod release;
pub mod repository;
pub mod tasks;

use std::path::Path;
use std::process::Command;

use reman::repository::Repository;
use tempfile::TempDir;

pub const ROOT_FILE: &str = r#"
[repository]
github = "owner/name"
tag = "{name}/v{version}"
changes = ".changes"

[repository.project]
skip = ["tests/**"]
"#;

pub struct Fixture {
    pub dir: TempDir,
}

impl Fixture {
    pub fn new() -> Self {
        let fixture = Fixture {
            dir: tempfile::tempdir().unwrap(),
        };

        fixture.run_git(&["init", "--quiet", "--initial-branch=main"]);
        fixture.write_file("reman.toml", ROOT_FILE);

        fixture
    }

    pub fn root(&self) -> &Path {
        self.dir.path()
    }

    pub fn write_file(&self, path: &str, text: &str) -> &Self {
        let absolute = self.root().join(path);

        std::fs::create_dir_all(absolute.parent().unwrap()).unwrap();
        std::fs::write(absolute, text.trim_start()).unwrap();

        self
    }

    pub fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.root().join(path)).unwrap()
    }

    pub fn exists(&self, path: &str) -> bool {
        self.root().join(path).exists()
    }

    pub fn commit(&self) -> &Self {
        self.run_git(&["add", "--all"]);
        self.run_git(&[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "commit",
        ]);

        self
    }

    pub fn tag(&self, name: &str) -> &Self {
        self.run_git(&[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.com",
            "tag",
            "-a",
            name,
            "-m",
            name,
        ]);

        self
    }

    pub fn run_git(&self, args: &[&str]) {
        let status = Command::new("git")
            .args(args)
            .current_dir(self.root())
            .status()
            .unwrap();

        assert!(status.success(), "git {args:?}");
    }

    pub fn repository(&self) -> Repository {
        Repository::load(self.root()).unwrap()
    }

    pub fn write_cargo_workspace(&self, path: &str) -> &Self {
        self.write_file(
            &format!("{path}/Cargo.toml"),
            "[workspace]\nmembers = [\"*\"]\n\n[workspace.package]\nversion = \"0.1.0\"\n",
        );

        self.write_file(
            &format!("{path}/reman.toml"),
            "[workspace]\nlanguage = \"rust\"\n",
        )
    }

    pub fn write_crate(
        &self,
        workspace: &str,
        name: &str,
        dependencies: &[&str],
        kind: Option<&str>,
    ) -> &Self {
        let dependencies = dependencies
            .iter()
            .map(|dependency| format!("{dependency} = {{ path = \"../{dependency}\" }}\n"))
            .collect::<String>();

        self.write_file(
            &format!("{workspace}/{name}/Cargo.toml"),
            &format!("[package]\nname = \"{name}\"\nversion.workspace = true\nedition = \"2024\"\n\n[dependencies]\n{dependencies}"),
        );
        self.write_file(&format!("{workspace}/{name}/src/lib.rs"), "");

        if let Some(kind) = kind {
            self.write_file(
                &format!("{workspace}/{name}/reman.toml"),
                &format!("[project]\nkind = \"{kind}\"\n"),
            )
            .write_file(
                &format!("{workspace}/{name}/CHANGELOG.md"),
                &format!("# {name}\n"),
            );
        }

        self
    }

    pub fn write_release_record(&self) -> &Self {
        let repository = self.repository();
        let versions = repository
            .projects()
            .map(|(_, node)| {
                format!(
                    "\"{}\" = \"{}\"\n",
                    node.id,
                    node.package.version.clone().unwrap_or_default()
                )
            })
            .collect::<String>();

        self.write_file(
            ".changes/release.toml",
            &format!("date = \"2026-01-01\"\n\n[versions]\n{versions}"),
        )
    }

    pub fn write_change_file(&self, name: &str, levels: &[(&str, &str)], note: &str) -> &Self {
        let header = levels
            .iter()
            .map(|(project, level)| format!("{project}: {level}\n"))
            .collect::<String>();

        self.write_file(
            &format!(".changes/pending/{name}.md"),
            &format!("---\n{header}---\n\n{note}\n"),
        )
    }
}
