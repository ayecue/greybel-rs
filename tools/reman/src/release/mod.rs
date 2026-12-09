pub mod changelog;
pub mod lock;
pub mod plan;

mod github;
mod publish;

use anyhow::{Context, Result};
use changelog::Changelog;
use jiff::civil::Date;
use lock::HistoryLock;
use plan::{Plan, Release};
pub use publish::{Publication, PublishOptions, Publisher};

use crate::changes::ReleaseRecord;
use crate::edits::EditTable;
use crate::language::{VersionChange, VersionSource};
use crate::repository::Repository;

pub struct Preparation {
    pub plan: Plan,
    pub edits: EditTable,
    pub locks: Vec<HistoryLock>,
}

impl Preparation {
    pub fn new(repository: &Repository, date: Date) -> Result<Self> {
        let mut preparation = Preparation {
            plan: Plan::from_change_files(repository)?,
            edits: EditTable::new(&repository.root),
            locks: Vec::new(),
        };

        if preparation.plan.is_empty() {
            return Ok(preparation);
        }

        preparation.locks = HistoryLock::find_all(repository, &preparation.plan)?;

        for release in &preparation.plan.releases {
            Self::write_release(repository, release, date, &mut preparation.edits)?;
        }

        let release_folder = repository.changes().release_path(date);

        for change in &preparation.plan.change_files {
            let text = preparation
                .edits
                .read(change)?
                .with_context(|| format!("{} is missing", change.display()))?;
            let name = change.file_name().context("a change file has a name")?;

            preparation.edits.write(&release_folder.join(name), text);
            preparation.edits.delete(change);
        }

        let record = preparation.record(repository, date);

        preparation
            .edits
            .write(&repository.changes().record_path(), record.render()?);

        Ok(preparation)
    }

    /// Writes the edits, then runs each lock command; a dry run only prints them.
    pub fn save(self, dry_run: bool) -> Result<()> {
        let root = self.edits.root().to_owned();

        self.edits.save(dry_run)?;

        for lock in &self.locks {
            println!("$ {}", lock.command);

            if dry_run {
                println!("(dry run: not run)");
            } else {
                lock.run(&root)?;
            }
        }

        Ok(())
    }

    fn write_release(
        repository: &Repository,
        release: &Release,
        date: Date,
        edits: &mut EditTable,
    ) -> Result<()> {
        let node = &repository.nodes[release.node];

        if node.language.version_source() == VersionSource::Manifest
            && release.version != release.previous
        {
            let change = VersionChange {
                package: &node.package,
                previous: &release.previous,
                version: &release.version,
                workspaces: &repository.workspace_paths(node.language),
            };

            node.language
                .write_version(&change, edits)
                .with_context(|| format!("writing the version of {}", node.id))?;
        }

        let path = node.changelog();
        let section = release.section(repository, date);
        let current = edits
            .read(&path)?
            .unwrap_or_else(|| Changelog::create_empty(&node.name));
        let text = Changelog::new(&current).insert_section(&section);

        edits.write(&path, text);

        Ok(())
    }

    fn record(&self, repository: &Repository, date: Date) -> ReleaseRecord {
        let mut record = ReleaseRecord {
            date,
            ..ReleaseRecord::default()
        };

        for (index, node) in repository.projects() {
            let version = self
                .plan
                .version_of(index)
                .map(str::to_owned)
                .or_else(|| node.package.version.clone());

            if let Some(version) = version {
                record.versions.insert(node.id.clone(), version);
            }
        }

        record
    }
}
