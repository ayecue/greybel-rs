use std::sync::Arc;

use greybel_documents::{PathResolution, Uri, Workspace};
use greybel_documents_fs_provider::FsProvider;
use greybel_type_analyzer::{Analyzer, Database, Diagnostic, DiagnosticOptions, Dialect, Severity};

use crate::server::request::{Location, RequestError, RequestProject, SourceDocument};

/// A source's workspace and the files checked: the entry first, then its imports sorted by URI.
pub struct Diagnosis {
    workspace: Workspace<Database>,
    files: Vec<Uri>,
    options: DiagnosticOptions,
}

/// A diagnostic and its document.
pub struct Problem {
    uri: Uri,
    diagnostic: Diagnostic,
}

impl Diagnosis {
    /// Loads `source` and all imported files.
    pub fn new(source: SourceDocument) -> Result<Self, RequestError> {
        let (entry, memory) = source.documents();
        let project = RequestProject::open(&entry, None)?;
        let provider = FsProvider::new(PathResolution::new(
            project.manifest.source.extensions.clone(),
        ))
        .with_memory(Arc::new(memory));
        let mut options = Analyzer::document_options(Dialect::GreyScript);

        options.parser.strict_mode = project.manifest.source.strict_mode;
        options.parser.syntax_features = project.manifest.source.syntax_settings().features();

        let mut workspace = Workspace::with_database(Database::default(), options);

        workspace.load(&entry, &provider)?;

        let mut files: Vec<Uri> = workspace
            .files()
            .map(|file| file.uri(workspace.db()).clone())
            .filter(|uri| *uri != entry)
            .collect();

        files.sort();
        files.insert(0, entry);

        Ok(Self {
            workspace,
            files,
            options: project.manifest.source.diagnostic_options(),
        })
    }

    /// Per-file diagnostics in file order, sorted by source position.
    pub fn problems(&self) -> Vec<Problem> {
        let analyzer = Analyzer::new(&self.workspace);

        self.files
            .iter()
            .flat_map(|uri| {
                let mut diagnostics = self.options.apply(analyzer.all_diagnostics(uri));

                diagnostics.sort_by_key(|diagnostic| {
                    (
                        diagnostic.range.start.line,
                        diagnostic.range.start.character,
                    )
                });

                diagnostics.into_iter().map(|diagnostic| Problem {
                    uri: uri.clone(),
                    diagnostic,
                })
            })
            .collect()
    }
}

impl Problem {
    /// Formats a diagnostic as `file:line:character: severity: message`.
    pub fn text(&self) -> String {
        let start = self.diagnostic.range.start;
        let severity = match self.diagnostic.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Information => "information",
            Severity::Hint => "hint",
        };

        format!(
            "{}: {severity}: {}",
            Location {
                uri: &self.uri.to_string(),
                line: start.line,
                character: start.character,
            },
            self.diagnostic.message
        )
    }
}
