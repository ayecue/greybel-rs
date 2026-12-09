mod settings;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
pub use settings::{ProjectBase, ProjectSettings, Setting};
use strum::{Display, EnumString, VariantNames};

use crate::language::{FileTree, Language};

pub const FILE_NAME: &str = "reman.toml";

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repository: Option<RepositoryTable>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<WorkspaceTable>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<ProjectTable>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub languages: IndexMap<&'static dyn Language, LanguageTable>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub tasks: IndexMap<String, TaskTable>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RepositoryTable {
    pub github: String,
    #[serde(default = "RepositoryTable::default_tag")]
    pub tag: String,
    #[serde(default = "RepositoryTable::default_changes")]
    pub changes: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<ProjectDefaultTable>,
}

impl RepositoryTable {
    pub fn new(github: String) -> Self {
        RepositoryTable {
            github,
            tag: Self::default_tag(),
            changes: Self::default_changes(),
            project: None,
        }
    }

    fn default_tag() -> String {
        "{name}/v{version}".to_owned()
    }

    fn default_changes() -> String {
        ".changes".to_owned()
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceTable {
    pub language: &'static dyn Language,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefix: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub development: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<ProjectDefaultTable>,
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LanguageTable {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub select: Option<Select>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub tasks: IndexMap<String, TaskTable>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lock: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectDefaultTable {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changelog: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skip: Option<Vec<String>>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectTable {
    pub kind: Kind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release: Option<bool>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub latest: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uses: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changelog: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skip: Option<Vec<String>>,
}

impl ProjectTable {
    pub fn new(kind: Kind) -> Self {
        ProjectTable {
            kind,
            release: None,
            latest: false,
            tag: None,
            uses: Vec::new(),
            changelog: None,
            skip: None,
        }
    }
}

#[derive(
    Clone, Copy, Debug, Deserialize, Display, EnumString, Eq, PartialEq, Serialize, VariantNames,
)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum Kind {
    App,
    Site,
    Library,
}

impl Kind {
    pub fn parse(text: &str) -> Result<Self> {
        text.parse()
            .map_err(|_| anyhow!("`{text}` is not a kind: {}", Kind::VARIANTS.join(", ")))
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Select {
    pub all: String,
    pub each: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PackageFilter {
    All,
    Library,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TaskTable {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suite: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub env: IndexMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub select: Option<Select>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub packages: Option<PackageFilter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<&'static dyn Language>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
}

impl TaskTable {
    pub fn merge(&self, other: &TaskTable) -> TaskTable {
        let mut env = self.env.clone();

        env.extend(other.env.clone());

        TaskTable {
            suite: other.suite.clone().or_else(|| self.suite.clone()),
            run: other.run.clone().or_else(|| self.run.clone()),
            fix: other.fix.clone().or_else(|| self.fix.clone()),
            cwd: other.cwd.clone().or_else(|| self.cwd.clone()),
            env,
            select: other.select.clone().or_else(|| self.select.clone()),
            packages: other.packages.or(self.packages),
            after: other.after.clone().or_else(|| self.after.clone()),
            language: other.language.or(self.language),
            enabled: other.enabled.or(self.enabled),
        }
    }
}

impl File {
    pub fn read(path: &Path) -> Result<Self> {
        let text =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;

        Self::parse(&text, path)
    }

    pub fn read_all(
        root: &Path,
        overlay: &[(PathBuf, String)],
    ) -> Result<BTreeMap<PathBuf, (PathBuf, File)>> {
        let is_file = |path: &Path| path.file_name().is_some_and(|name| name == FILE_NAME);
        let folder = |path: &Path| path.parent().unwrap_or(Path::new("")).to_path_buf();
        let mut files = BTreeMap::new();

        for path in FileTree::new(root).files(Path::new(""), is_file) {
            let file = File::read(&root.join(&path))?;

            files.insert(folder(&path), (path, file));
        }

        for (path, text) in overlay.iter().filter(|(path, _)| is_file(path)) {
            files.insert(folder(path), (path.clone(), File::parse(text, path)?));
        }

        Ok(files)
    }

    pub fn parse(text: &str, path: &Path) -> Result<Self> {
        toml::from_str(text)
            .with_context(|| format!("{} is not a valid reman.toml", path.display()))
    }

    pub fn render(&self) -> Result<String> {
        Ok(toml::to_string(self)?)
    }
}
