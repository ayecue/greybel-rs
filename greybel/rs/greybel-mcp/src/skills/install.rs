use std::io;
use std::path::{Path, PathBuf};

use super::{BundledSkill, SkillFrontmatter, SkillLibrary};

#[derive(Debug, thiserror::Error)]
pub enum SkillInstallError {
    #[error(
        "{} exists and wasn't written by Greybel; pass --force to replace it.",
        folder.display()
    )]
    UnmanagedSkill { folder: PathBuf },
    #[error("Couldn't write {}: {source}", path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

/// Writes the bundled skills into a skills folder, such as `.agents/skills`, one folder per skill.
#[derive(Debug, Clone)]
pub struct SkillInstallation {
    /// The skills folder.
    pub folder: PathBuf,
    /// Replaces skill folders of the same names that Greybel didn't write.
    pub force: bool,
}

impl SkillInstallation {
    /// The `.agents/skills` folder of `base`: a project folder for that project, the home folder for every project.
    #[must_use]
    pub fn skills_folder(base: &Path) -> PathBuf {
        base.join(".agents").join("skills")
    }

    /// Writes every bundled skill and returns their folders. A skill folder Greybel wrote before is replaced; any
    /// other folder of the same name only with [`Self::force`]. Checks every folder before writing any.
    pub fn install(&self) -> Result<Vec<PathBuf>, SkillInstallError> {
        for skill in SkillLibrary::SKILLS {
            let folder = self.folder.join(skill.name);

            if folder.exists() && !self.force && !Self::is_generated(&folder) {
                return Err(SkillInstallError::UnmanagedSkill { folder });
            }
        }

        SkillLibrary::SKILLS
            .iter()
            .map(|skill| self.write(skill))
            .collect()
    }

    fn write(&self, skill: &BundledSkill) -> Result<PathBuf, SkillInstallError> {
        let folder = self.folder.join(skill.name);
        let failure = |path: &Path| {
            let path = path.to_owned();

            move |source| SkillInstallError::Write { path, source }
        };

        if folder.exists() {
            std::fs::remove_dir_all(&folder).map_err(failure(&folder))?;
        }

        for file in skill.files {
            let path = folder.join(file.path);

            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(failure(parent))?;
            }

            std::fs::write(&path, file.text).map_err(failure(&path))?;
        }

        Ok(folder)
    }

    /// Whether `folder`'s `SKILL.md` marks it as written by Greybel.
    fn is_generated(folder: &Path) -> bool {
        std::fs::read_to_string(folder.join(BundledSkill::MANIFEST))
            .is_ok_and(|text| SkillFrontmatter::parse(&text).is_generated())
    }
}
