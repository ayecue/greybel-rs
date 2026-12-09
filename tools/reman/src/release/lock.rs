use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use indexmap::IndexMap;

use super::plan::Plan;
use crate::language::Language;
use crate::paths::PathExt;
use crate::repository::Repository;

pub const FOLDERS: &str = "{folders}";

/// The configured `lock` command of a language, given the folders of its planned definitions
/// whose newest version is open.
#[derive(Clone, Debug)]
pub struct HistoryLock {
    pub command: String,
}

impl HistoryLock {
    pub fn find_all(repository: &Repository, plan: &Plan) -> Result<Vec<HistoryLock>> {
        let mut nodes = IndexMap::<&'static dyn Language, Vec<usize>>::new();

        for release in &plan.releases {
            let node = &repository.nodes[release.node];

            if node
                .language
                .has_open_version(&repository.root, &node.package)
                .with_context(|| format!("reading the history of {}", node.id))?
            {
                nodes.entry(node.language).or_default().push(release.node);
            }
        }

        let mut locks = Vec::new();

        for (language, indexes) in nodes {
            let Some(command) = repository
                .languages
                .get(&language)
                .and_then(|table| table.lock.as_deref())
            else {
                let node = &repository.nodes[indexes[0]];

                bail!(
                    "{} {} is open; set `lock` in [languages.{language}] to lock it on release",
                    node.id,
                    node.package.version.as_deref().unwrap_or_default()
                );
            };
            let folders = Self::order_imports_first(repository, &indexes)?
                .into_iter()
                .map(|index| Self::quote(&repository.nodes[index].path().to_slash()))
                .collect::<Vec<_>>();

            locks.push(HistoryLock {
                command: command.replace(FOLDERS, &folders.join(" ")),
            });
        }

        Ok(locks)
    }

    /// Puts each definition after the definitions it imports: locking an importer also locks its open imports,
    /// and `lock` fails on a folder without an open version.
    fn order_imports_first(repository: &Repository, indexes: &[usize]) -> Result<Vec<usize>> {
        let mut imports = BTreeMap::new();

        for &index in indexes {
            let node = &repository.nodes[index];
            let names = node
                .language
                .read_imports(&repository.root, &node.package)
                .with_context(|| format!("reading the imports of {}", node.id))?;

            imports.insert(
                index,
                indexes
                    .iter()
                    .copied()
                    .filter(|other| names.contains(&repository.nodes[*other].name))
                    .collect::<Vec<_>>(),
            );
        }

        let mut order = Vec::with_capacity(indexes.len());
        let mut remainder = indexes.to_vec();

        while !remainder.is_empty() {
            let ready = remainder
                .iter()
                .position(|index| imports[index].iter().all(|import| order.contains(import)))
                .unwrap_or(0);

            order.push(remainder.remove(ready));
        }

        Ok(order)
    }

    pub fn run(&self, root: &Path) -> Result<()> {
        let output = Command::new("sh")
            .arg("-c")
            .arg(&self.command)
            .current_dir(root)
            .output()
            .with_context(|| format!("running `{}`; `sh` must be on PATH", self.command))?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);

        if !output.status.success() {
            bail!(
                "`{}` failed ({}):\n{}{}",
                self.command,
                output.status,
                stdout,
                stderr
            );
        }

        print!("{stdout}");
        eprint!("{stderr}");

        Ok(())
    }

    fn quote(text: &str) -> String {
        let is_plain = !text.is_empty()
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "/._-+:@%,".contains(c));

        if is_plain {
            text.to_owned()
        } else {
            format!("'{}'", text.replace('\'', r"'\''"))
        }
    }
}
