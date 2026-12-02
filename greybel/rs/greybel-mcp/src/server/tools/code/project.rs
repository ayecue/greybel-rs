use std::collections::HashMap;
use std::path::{Path, PathBuf};

use greybel_builder::SourceMapIndex;
use greybel_core::{ColumnSettings, LineIndex, Position};
use greybel_documents::{PathResolution, ResourceProvider, Uri, Workspace};
use greybel_documents_fs_provider::FsProvider;
use greybel_library::Library;
use greybel_project::Manifest;
use greybel_type_analyzer::{Analyzer, Database, Dialect};

use super::CodeError;
use crate::server::request::{Location, RequestError, RequestProject};

pub struct CodeProject {
    workspace: Workspace<Database>,
    files: Vec<Uri>,
    library_files: Vec<Uri>,
}

impl CodeProject {
    pub fn open(path: Option<&str>) -> Result<Self, CodeError> {
        let current = FsProvider::read_current_folder();
        let folder = match path.map(Path::new) {
            Some(path) if path.is_dir() => FsProvider::create_uri(path),
            Some(path) if path.is_file() => FsProvider::create_uri(path)
                .dirname()
                .unwrap_or_else(|_| current.clone()),
            Some(path) => return Err(CodeError::UnknownFile(path.display().to_string())),
            None => current.clone(),
        };
        let manifest_location = folder
            .join_path(&[greybel_project::Project::FILE_NAME])
            .unwrap_or_else(|_| folder.clone());
        let project = RequestProject::open(&manifest_location, None)?;
        let is_in_current = folder.to_string().starts_with(&current.to_string());
        let root = project
            .root
            .clone()
            .unwrap_or(if is_in_current { current } else { folder });
        let manifest = &project.manifest;
        let provider = FsProvider::new(
            PathResolution::new(manifest.source.extensions.clone()).with_folders([root.clone()]),
        );
        let files = Self::find_source_files(&provider, &root, manifest);
        let mut options = Analyzer::document_options(Dialect::GreyScript);

        options.parser.strict_mode = manifest.source.strict_mode;
        options.parser.syntax_features = manifest.source.syntax_settings().features();
        options.parser.environment = project.build_variables.clone().into_iter().collect();

        let mut workspace = Workspace::with_database(Database::default(), options);

        for file in &files {
            if provider.read(file).ok().flatten().is_some() {
                workspace
                    .load(file, &provider)
                    .map_err(RequestError::from)?;
            }
        }

        let library_files = Library::public_names()
            .filter_map(|name| Library::resolve(&format!("{}:{name}", Library::SCHEME)))
            .filter(|uri| workspace.load(uri, &provider).is_ok())
            .collect();

        Ok(Self {
            workspace,
            files,
            library_files,
        })
    }

    /// The project's source files below `root`, without `source.exclude` matches and build folders.
    pub fn find_source_files(provider: &FsProvider, root: &Uri, manifest: &Manifest) -> Vec<Uri> {
        let pattern = match manifest.source.extensions.as_slice() {
            [extension] => format!("**/*.{extension}"),
            extensions => format!("**/*.{{{}}}", extensions.join(",")),
        };
        let exclude =
            (!manifest.source.exclude.is_empty()).then_some(manifest.source.exclude.as_str());
        let output = Self::resolve_output_prefix(root, &manifest.build.output);
        let mut build_folders = BuildFolderTable::default();

        provider
            .find(&pattern, exclude)
            .into_iter()
            .filter(|file| {
                output
                    .as_ref()
                    .is_none_or(|output| !file.to_string().starts_with(output))
                    && !build_folders.contains(file, root)
            })
            .collect()
    }

    fn resolve_output_prefix(root: &Uri, output: &str) -> Option<String> {
        let segments: Vec<&str> = output
            .split(['/', '\\'])
            .filter(|segment| !segment.is_empty() && *segment != ".")
            .collect();

        if segments.is_empty() {
            return None;
        }

        let folder = root.join_path(&segments).ok()?.to_string();

        Some(format!("{}/", folder.trim_end_matches('/')))
    }

    pub fn analyzer(&self) -> Analyzer<'_> {
        Analyzer::new(&self.workspace)
    }

    pub fn files(&self) -> &[Uri] {
        &self.files
    }

    /// Greybel's `greybel:` modules, which every project can import.
    pub fn library_files(&self) -> &[Uri] {
        &self.library_files
    }

    pub fn module_files(&self, entry: &Uri) -> Vec<Uri> {
        self.workspace.module_graph(entry).map_or_else(
            |_| vec![entry.clone()],
            |graph| graph.ids().map(|id| graph.module(id).uri.clone()).collect(),
        )
    }

    pub fn resolve_folder(path: &str) -> Uri {
        FsProvider::create_uri(Path::new(path))
    }

    /// A project file, or a `greybel:` module such as `greybel:canvas`.
    pub fn resolve_file(&self, path: &str) -> Result<Uri, CodeError> {
        let uri = Library::resolve(path).unwrap_or_else(|| FsProvider::create_uri(Path::new(path)));

        if self.workspace.file(&uri).is_some() {
            Ok(uri)
        } else {
            Err(CodeError::UnknownFile(path.to_owned()))
        }
    }

    pub fn read_text(&self, uri: &Uri) -> Option<String> {
        self.workspace.text(uri).map(|text| text.to_string())
    }

    pub fn read_line_text(&self, uri: &Uri, line: u32) -> String {
        self.read_text(uri)
            .and_then(|text| {
                text.lines()
                    .nth(line.saturating_sub(1) as usize)
                    .map(|line| line.trim().to_owned())
            })
            .unwrap_or_default()
    }

    pub fn slice(&self, uri: &Uri, start: Position, end: Position) -> Option<String> {
        let text = self.read_text(uri)?;
        let lines = LineIndex::new(&text);
        let start = lines.offset(start, ColumnSettings::default())? as usize;
        let end = lines.offset(end, ColumnSettings::default())? as usize;

        text.get(start..end).map(str::to_owned)
    }

    pub fn format_place(uri: &Uri, position: Position) -> String {
        Location {
            uri: &uri.to_string(),
            line: position.line,
            character: position.character,
        }
        .to_string()
    }
}

/// Folders a build wrote, found by the `.greybel-source-maps.json` every build writes beside its files, so code
/// tools skip builds into folders other than the project's output.
#[derive(Default)]
struct BuildFolderTable {
    folders: HashMap<PathBuf, bool>,
}

impl BuildFolderTable {
    fn contains(&mut self, file: &Uri, root: &Uri) -> bool {
        let root = PathBuf::from(root.fs_path());
        let path = PathBuf::from(file.fs_path());

        path.ancestors()
            .skip(1)
            .take_while(|folder| folder.starts_with(&root))
            .any(|folder| self.is_build_folder(folder))
    }

    fn is_build_folder(&mut self, folder: &Path) -> bool {
        *self
            .folders
            .entry(folder.to_owned())
            .or_insert_with(|| folder.join(SourceMapIndex::FILE_NAME).is_file())
    }
}
