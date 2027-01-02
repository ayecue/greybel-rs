use greybel_core::{Ast, ColumnSettings, NodeKind, Span};
use greybel_documents::{Import, ImportKind, PathResolution, SourceFile, Uri};

use super::RelativePath;
use crate::analyzer::Analyzer;
use crate::ide::{TextEdit, WorkspaceEdit};

/// Old and new URIs of renamed files and folders.
#[derive(Debug, Clone, Copy)]
pub struct FileRenameTable<'a>(pub &'a [(Uri, Uri)]);

impl FileRenameTable<'_> {
    /// The new URI of `uri` if it or a parent folder is renamed.
    fn target(self, uri: &Uri) -> Option<Uri> {
        self.0
            .iter()
            .find_map(|(old, new)| match PathResolution::strip_folder(old, uri)? {
                "" => Some(new.clone()),
                path => new.join_path(&[path]).ok(),
            })
    }
}

impl Analyzer<'_> {
    /// Files that `rename_files` may edit; load them into the workspace before calling `rename_files`.
    #[must_use]
    pub fn import_update_candidates(&self, renames: FileRenameTable<'_>) -> Vec<Uri> {
        let mut uris: Vec<Uri> = self
            .import_adjacency()
            .into_iter()
            .filter(|(origin, targets)| {
                renames.target(origin).is_some()
                    || targets
                        .iter()
                        .any(|target| renames.target(target).is_some())
            })
            .map(|(origin, _)| origin)
            .collect();

        uris.sort();

        uris
    }

    /// Import path edits for `renames`, keyed by pre-rename URIs. Skips `import_code`, whose paths refer to game files.
    #[must_use]
    pub fn rename_files(&self, renames: FileRenameTable<'_>) -> WorkspaceEdit {
        let db = self.workspace().db();
        let mut edit = WorkspaceEdit::default();

        for uri in self.import_update_candidates(renames) {
            let Some(file) = self.workspace().file(&uri) else {
                continue;
            };
            let Some(ast) = file.parse(db).ast() else {
                continue;
            };
            let edits: Vec<TextEdit> = file
                .imports(db)
                .iter()
                .filter(|import| import.kind != ImportKind::NativeImport)
                .filter_map(|import| self.import_path_edit(file, ast, import, renames))
                .collect();

            if !edits.is_empty() {
                edit.changes.insert(uri, edits);
            }
        }

        edit
    }

    fn import_path_edit(
        self,
        file: SourceFile,
        ast: &Ast,
        import: &Import,
        renames: FileRenameTable<'_>,
    ) -> Option<TextEdit> {
        let db = self.workspace().db();
        let source = file.uri(db);
        let target = file.links(db).get(&import.target)?.uri(db);
        let new_source = renames.target(source).unwrap_or_else(|| source.clone());
        let new_target = renames.target(target).unwrap_or_else(|| target.clone());
        let resolution = &file.project(db).options(db).resolution;
        let is_same = |uri: &Uri| uri.comparable_path() == new_target.comparable_path();
        let leads_to_target =
            |path: &str| is_same(&resolution.resolve(&resolution.join(&new_source, path), is_same));

        if leads_to_target(&import.target) {
            return None;
        }

        let root_path = import
            .target
            .starts_with('/')
            .then(|| {
                let folder = resolution.find_folder(&new_source)?;

                PathResolution::strip_folder(folder, &new_target).map(|path| format!("/{path}"))
            })
            .flatten();
        let mut path = match root_path {
            Some(path) => path,
            None => RelativePath::resolve(&new_source, &new_target)?,
        };

        if import.target.starts_with("./") && !path.starts_with("../") {
            path.insert_str(0, "./");
        }

        let has_extension = |path: &str| {
            resolution
                .extensions()
                .iter()
                .find(|extension| {
                    path.strip_suffix(extension.as_str())
                        .is_some_and(|stem| stem.ends_with('.'))
                })
                .map(String::len)
        };

        if has_extension(&import.target).is_none()
            && let Some(length) = has_extension(&path)
        {
            let stem = &path[..path.len() - length - 1];

            if leads_to_target(stem) {
                path = stem.to_owned();
            }
        }

        let span = match ast.kind(import.node) {
            NodeKind::Inject(inject) => inject.path.span(),
            _ => Self::import_path(ast, import.node)?,
        };
        let text = ast.slice(span);
        // The closing quote is absent while the path is being written.
        let has_end_quote = text.len() > 1 && text.ends_with('"');
        let span = Span::new(
            span.start + u32::from(text.starts_with('"')),
            span.end - u32::from(has_end_quote),
        );

        Some(TextEdit {
            range: ast.lines().range(span, ColumnSettings::default()),
            new_text: path,
        })
    }
}
