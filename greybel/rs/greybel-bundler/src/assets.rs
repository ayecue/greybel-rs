use std::collections::BTreeMap;
use std::fmt::Write as _;

use greybel_documents::{AsyncResourceProvider, FilePattern, PathResolution, Uri};
use greybel_source_map::SourceMap;

use crate::destination::Destination;
use crate::game_text::GameText;
use crate::output::{BuildOutput, OutputFile};

/// Which project files a build copies into the game unchanged, and the in-game folder they go to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetSelection {
    pub files: Vec<String>,
    pub exclude: Vec<String>,
    /// Absolute in-game folder.
    pub ingame_folder: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetFile {
    pub source: Uri,
    /// Path within the project folder, and within the in-game asset folder.
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetBundle {
    pub ingame_folder: String,
    pub files: Vec<AssetFile>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum AssetError {
    #[error("The asset pattern `{0}` matches no file.")]
    UnmatchedPattern(String),
    #[error("The asset pattern `{0}` is not a valid glob.")]
    InvalidPattern(String),
    #[error("The asset {0} can't be read as text: {1}")]
    Unreadable(String, String),
    #[error(
        "The asset {path} has {characters} characters; Grey Hack saves at most {} per file.",
        BuildOutput::GAME_FILE_LIMIT
    )]
    SizeOverLimit { path: String, characters: usize },
    #[error(
        "{} names Greybel's record of uploaded assets; rename the asset.",
        AssetRecord::FILE_NAME
    )]
    ReservedName,
    #[error(
        "The asset {asset} and the build file {build_file} would both be {ingame_path} in the game."
    )]
    Collision {
        asset: String,
        build_file: String,
        ingame_path: String,
    },
}

impl AssetSelection {
    /// Reads every matched file within `root`; each pattern must match at least one file.
    pub async fn collect(
        &self,
        root: &Uri,
        provider: &impl AsyncResourceProvider,
    ) -> Result<AssetBundle, AssetError> {
        let exclusions = self
            .exclude
            .iter()
            .map(|pattern| {
                FilePattern::new(pattern, None)
                    .ok_or_else(|| AssetError::InvalidPattern(pattern.clone()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut sources = BTreeMap::new();

        for pattern in &self.files {
            if FilePattern::new(pattern, None).is_none() {
                return Err(AssetError::InvalidPattern(pattern.clone()));
            }

            let matches = provider
                .find_files(root, pattern, None)
                .await
                .map_err(|error| AssetError::Unreadable(pattern.clone(), error.to_string()))?;
            let mut has_match = false;

            for source in matches {
                let Some(path) = PathResolution::strip_folder(root, &source)
                    .filter(|path| !path.is_empty())
                    .map(str::to_owned)
                else {
                    continue;
                };

                if exclusions
                    .iter()
                    .any(|exclusion| exclusion.includes_file(&path))
                {
                    continue;
                }

                if path == AssetRecord::FILE_NAME {
                    return Err(AssetError::ReservedName);
                }

                has_match = true;
                sources.insert(path, source);
            }

            if !has_match {
                return Err(AssetError::UnmatchedPattern(pattern.clone()));
            }
        }

        let mut files = Vec::with_capacity(sources.len());

        for (path, source) in sources {
            let content = provider
                .read(&source)
                .await
                .map_err(|error| AssetError::Unreadable(path.clone(), error.to_string()))?
                .ok_or_else(|| {
                    AssetError::Unreadable(path.clone(), "the file is missing".to_owned())
                })?;
            let characters = GameText(&content).len();

            if characters > BuildOutput::GAME_FILE_LIMIT {
                return Err(AssetError::SizeOverLimit { path, characters });
            }

            files.push(AssetFile {
                source,
                path,
                content,
            });
        }

        Ok(AssetBundle {
            ingame_folder: self.ingame_folder.trim_end_matches('/').to_owned(),
            files,
        })
    }
}

impl AssetBundle {
    #[must_use]
    pub fn ingame_path(&self, file: &AssetFile) -> String {
        format!("{}/{}", self.ingame_folder, file.path)
    }

    /// Fails when an asset lands on the in-game path of a build file.
    pub fn check_collisions(&self, output: &BuildOutput) -> Result<(), AssetError> {
        for file in &self.files {
            let ingame_path = self.ingame_path(file);

            if let Some(build_file) = output
                .files
                .iter()
                .find(|build_file| output.ingame_path(build_file) == ingame_path)
            {
                return Err(AssetError::Collision {
                    asset: file.path.clone(),
                    build_file: build_file.path.clone(),
                    ingame_path,
                });
            }
        }

        Ok(())
    }

    /// The written assets of `upload` and the new record as a plain file import into the in-game folder.
    #[must_use]
    pub fn to_output(&self, root: &Uri, upload: &AssetUpload<'_>) -> BuildOutput {
        let sources: Vec<Uri> = self.files.iter().map(|file| file.source.clone()).collect();
        let record = OutputFile {
            source: root.clone(),
            path: AssetRecord::FILE_NAME.to_owned(),
            code: upload.record.format(),
            source_map: SourceMap::default(),
        };

        BuildOutput {
            root: root.clone(),
            files: upload
                .writes
                .iter()
                .map(|file| OutputFile {
                    source: file.source.clone(),
                    path: file.path.clone(),
                    code: file.content.clone(),
                    source_map: SourceMap::default(),
                })
                .chain([record])
                .collect(),
            entries: Vec::new(),
            destination: Destination::new(&self.ingame_folder, &mut fastrand::Rng::new(), &sources),
            auto_compile: None,
            split_parts: 0,
        }
    }

    /// Where an asset goes in the build output folder: its in-game path below `ingame_directory`, or the in-game
    /// path without its leading `/` when the asset folder is elsewhere.
    #[must_use]
    pub fn output_path(&self, file: &AssetFile, ingame_directory: &str) -> String {
        let ingame_path = self.ingame_path(file);
        let directory = format!("{}/", ingame_directory.trim_end_matches('/'));

        ingame_path
            .strip_prefix(&directory)
            .unwrap_or_else(|| ingame_path.trim_start_matches('/'))
            .to_owned()
    }
}

/// The assets an asset folder contains, by path, with a hash of each one's content: `.greybel-assets` in the folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AssetRecord {
    hashes: BTreeMap<String, u64>,
}

/// What an upload into an asset folder writes and deletes, given the folder's previous record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetUpload<'a> {
    pub writes: Vec<&'a AssetFile>,
    /// Paths within the asset folder that the previous record lists and the project no longer has.
    pub deletions: Vec<String>,
    pub unchanged_count: usize,
    pub record: AssetRecord,
    /// The folder's record already lists the bundle's assets with their content.
    pub is_record_current: bool,
}

impl AssetRecord {
    pub const FILE_NAME: &str = ".greybel-assets";
    const HEADER: &str = "greybel-assets 1";

    /// `None` for text in another format, so that the folder's assets are all written again.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();

        if lines.next()? != Self::HEADER {
            return None;
        }

        let mut hashes = BTreeMap::new();

        for line in lines.filter(|line| !line.is_empty()) {
            let (hash, path) = line.split_once(' ')?;

            hashes.insert(path.to_owned(), u64::from_str_radix(hash, 16).ok()?);
        }

        Some(Self { hashes })
    }

    #[must_use]
    pub fn format(&self) -> String {
        let mut text = Self::HEADER.to_owned();

        for (path, hash) in &self.hashes {
            let _ = write!(text, "\n{hash:016x} {path}");
        }

        text
    }

    /// 64-bit FNV-1a of the content's UTF-8 bytes.
    #[must_use]
    pub fn hash(content: &str) -> u64 {
        content.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
    }
}

impl AssetUpload<'_> {
    #[must_use]
    pub fn describe(&self) -> String {
        format!(
            "Assets: {} written, {} unchanged, {} deleted.",
            self.writes.len(),
            self.unchanged_count,
            self.deletions.len()
        )
    }
}

impl AssetBundle {
    const MISPLACEMENT_LIMIT: usize = 5;

    /// The upload's counts with the folder and the in-game path of the first asset, since each asset has its
    /// project-relative path below the folder.
    #[must_use]
    pub fn summarize(&self, upload: &AssetUpload<'_>) -> String {
        match self.files.first() {
            Some(first) => format!(
                "{} They are in {}/: {} is {}.",
                upload.describe(),
                self.ingame_folder,
                first.path,
                self.ingame_path(first)
            ),
            None => upload.describe(),
        }
    }

    /// For each path a program found no file at, the asset with the same file name at another path.
    #[must_use]
    pub fn find_misplacements(&self, missing_paths: &[String]) -> Vec<String> {
        missing_paths
            .iter()
            .filter_map(|absent_path| {
                let name = absent_path.rsplit('/').next()?;

                self.files
                    .iter()
                    .map(|file| self.ingame_path(file))
                    .find(|ingame_path| {
                        ingame_path.rsplit('/').next() == Some(name) && ingame_path != absent_path
                    })
                    .map(|ingame_path| {
                        format!("File(\"{absent_path}\") found no file; the asset {name} is at {ingame_path}.")
                    })
            })
            .take(Self::MISPLACEMENT_LIMIT)
            .collect()
    }

    #[must_use]
    pub fn record_path(&self) -> String {
        format!("{}/{}", self.ingame_folder, AssetRecord::FILE_NAME)
    }

    /// Writes the assets whose content differs from `previous`, or all of them without one, and deletes what
    /// `previous` lists that the bundle no longer has.
    #[must_use]
    pub fn plan_upload(&self, previous: Option<&AssetRecord>) -> AssetUpload<'_> {
        let record = AssetRecord {
            hashes: self
                .files
                .iter()
                .map(|file| (file.path.clone(), AssetRecord::hash(&file.content)))
                .collect(),
        };
        let writes: Vec<&AssetFile> = self
            .files
            .iter()
            .filter(|file| {
                previous.and_then(|previous| previous.hashes.get(&file.path))
                    != record.hashes.get(&file.path)
            })
            .collect();
        let deletions = previous
            .map(|previous| {
                previous
                    .hashes
                    .keys()
                    .filter(|path| !record.hashes.contains_key(*path))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();

        AssetUpload {
            unchanged_count: self.files.len() - writes.len(),
            is_record_current: previous == Some(&record),
            writes,
            deletions,
            record,
        }
    }
}
