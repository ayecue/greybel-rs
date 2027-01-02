use std::borrow::Cow;

use greybel_core::{Ast, LiteralValue, NodeKind, Position, Span};
use greybel_documents::{ImportKind, SourceFile, Uri};
use greybel_symbols::annotations::TAG_PREFIX;
use rustc_hash::{FxHashMap, FxHashSet};

use super::Analyzer;
use crate::analysis::Analysis;
use crate::annotation::type_name_at;
use crate::ide::SourceText;
use crate::model::DocumentIndex;

impl<'w> Analyzer<'w> {
    /// Program root URIs to analyze first for `definition`, `references` and `rename` at `position`, with `new_name`.
    #[must_use]
    pub fn search_program_uris(
        &self,
        uri: &Uri,
        position: Position,
        new_name: Option<&str>,
    ) -> Vec<Uri> {
        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Vec::new();
        };

        self.search_roots(file, Self::name_at(ast, offset).as_deref(), new_name)
            .into_iter()
            .map(|root| root.uri(self.workspace.db()).clone())
            .collect()
    }

    pub(crate) fn analyses_of(
        self,
        file: SourceFile,
        name: Option<&str>,
    ) -> Vec<(&'w Analysis, DocumentIndex)> {
        self.analyses_with_names(file, name, None)
    }

    /// Analyses containing `file` from `file` itself and dependent program roots covering `name` or `new_name`.
    pub(crate) fn analyses_with_names(
        self,
        file: SourceFile,
        name: Option<&str>,
        new_name: Option<&str>,
    ) -> Vec<(&'w Analysis, DocumentIndex)> {
        self.search_roots(file, name, new_name)
            .into_iter()
            .filter_map(|root| {
                let analysis = self.file_analysis(root)?;

                Some((analysis, analysis.document(file)?))
            })
            .collect()
    }

    fn search_roots(
        self,
        file: SourceFile,
        name: Option<&str>,
        new_name: Option<&str>,
    ) -> Vec<SourceFile> {
        let mut roots = vec![file];
        let dependents = self.dependent_files(file);

        let Some(name) = name else {
            let mut program_files = self.collect_program_files(file);

            for root in dependents {
                if !program_files.contains(&root) {
                    program_files.extend(self.collect_program_files(root));
                    roots.push(root);
                }
            }

            return roots;
        };

        let mut program_files = self.collect_analyzed_files(file);
        let mut name_files: FxHashMap<SourceFile, bool> = FxHashMap::default();
        let mut candidates: Vec<(SourceFile, Vec<(SourceFile, bool)>)> = dependents
            .into_iter()
            .map(|root| {
                let files = self
                    .collect_analyzed_files(root)
                    .into_iter()
                    .filter(|&(file, _)| {
                        *name_files.entry(file).or_insert_with(|| {
                            self.can_use_name(file, name)
                                || new_name.is_some_and(|name| self.can_use_name(file, name))
                        })
                    })
                    .collect();

                (root, files)
            })
            .collect();

        // Greedy set cover: pick the program root covering the most remaining files first.
        loop {
            candidates.retain_mut(|(root, files)| {
                files.retain(|file| !program_files.contains(file));

                !files.is_empty() && !program_files.contains(&(*root, true))
            });

            let Some(index) = (0..candidates.len())
                .rev()
                .max_by_key(|&index| candidates[index].1.len())
            else {
                return roots;
            };
            let (root, _) = candidates.remove(index);

            program_files.extend(self.collect_analyzed_files(root));
            roots.push(root);
        }
    }

    /// Files analyzed for `root`, paired with whether their code runs there (`false` for type-only reads).
    fn collect_analyzed_files(self, root: SourceFile) -> FxHashSet<(SourceFile, bool)> {
        let run_files = self.collect_program_files(root).into_iter();
        let dependency_files = self
            .collect_transitive_dependencies(root, ImportKind::is_dependency)
            .into_iter();

        run_files
            .map(|file| (file, true))
            .chain(dependency_files.map(|file| (file, false)))
            .collect()
    }

    /// Name at `offset`, or the decoded string value when `offset` is on a string literal (e.g. `"max-level"`).
    pub(crate) fn name_at(ast: &Ast, offset: u32) -> Option<Cow<'_, str>> {
        let string = ast
            .path_at(offset)
            .last()
            .and_then(|&node| match ast.kind(node) {
                NodeKind::Literal(literal) => match literal.value {
                    LiteralValue::String(text) => Some(ast.read(text)),
                    _ => None,
                },
                _ => None,
            });

        string.or_else(|| {
            SourceText::new(ast.source())
                .word_at(offset as usize)
                .map(Cow::Borrowed)
        })
    }

    /// Whether `name` occurs in code, a type annotation or tag comment, or as a complete string literal.
    pub(crate) fn can_use_name(self, file: SourceFile, name: &str) -> bool {
        let db = self.workspace.db();
        let Some(text) = file.text(db) else {
            return false;
        };
        let source = SourceText::new(text);
        let written_name = name.replace('"', "\"\"");
        let mut places = source.find_name(&written_name).peekable();

        if places.peek().is_none() {
            return false;
        }

        let Some(ast) = file.parse(db).ast() else {
            return true;
        };
        let strings: Vec<(Span, bool)> = ast
            .nodes()
            .iter()
            .filter_map(|(_, node)| match &node.kind {
                NodeKind::Literal(literal) => match literal.value {
                    LiteralValue::String(text) => Some((text.span(), ast.read(text) == name)),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        let string_at = |offset: usize| {
            strings
                .iter()
                .find(|(span, _)| span.start as usize <= offset && offset < span.end as usize)
        };

        places.any(|place| match string_at(place) {
            Some(&(_, is_name)) => is_name,
            None => !Self::is_in_plain_comment(ast, place),
        })
    }

    /// Whether `offset` is in the text of a comment: not on a line with a tag, and not at a type name. `//import` is
    /// parsed as an import.
    fn is_in_plain_comment(ast: &Ast, offset: usize) -> bool {
        let Ok(offset) = u32::try_from(offset) else {
            return false;
        };
        let is_comment = ast
            .comments
            .iter()
            .any(|comment| comment.span.start <= offset && offset < comment.span.end);

        is_comment
            && !SourceText::new(ast.source())
                .line_at(offset as usize)
                .contains(TAG_PREFIX)
            && type_name_at(ast, offset).is_none()
    }

    /// Transitive importers of `file` via any import kind, entry files (not run by another file) first.
    fn dependent_files(self, file: SourceFile) -> Vec<SourceFile> {
        let importers = self.importers(ImportKind::runs_code);
        let (roots, others): (Vec<Uri>, Vec<Uri>) = self
            .dependent_uris(file.uri(self.workspace.db()), ImportKind::is_dependency)
            .into_iter()
            .partition(|dependent| !importers.contains_key(dependent));

        roots
            .iter()
            .chain(&others)
            .filter_map(|dependent| self.workspace.file(dependent))
            .collect()
    }

    /// `root` and the files whose code runs in it (excluding type-only includes).
    pub(crate) fn collect_program_files(self, root: SourceFile) -> FxHashSet<SourceFile> {
        self.collect_transitive_dependencies(root, ImportKind::runs_code)
    }

    /// Analyses of `file` in programs that import it with `#import ... from "..."` under any binding name.
    pub(crate) fn analyses_of_module_importers(
        self,
        file: SourceFile,
    ) -> Vec<(&'w Analysis, DocumentIndex)> {
        let db = self.workspace.db();
        let importers = self.importers(|kind| kind == ImportKind::Import);
        let direct: FxHashSet<SourceFile> = importers
            .get(file.uri(db))
            .into_iter()
            .flatten()
            .filter_map(|uri| self.workspace.file(uri))
            .collect();

        if direct.is_empty() {
            return Vec::new();
        }

        let mut program_files = self.collect_program_files(file);
        let mut roots = Vec::new();

        for root in self.dependent_files(file) {
            if program_files.contains(&root) {
                continue;
            }

            let files = self.collect_program_files(root);

            if files.iter().any(|candidate| direct.contains(candidate)) {
                program_files.extend(files);
                roots.push(root);
            }
        }

        roots
            .into_iter()
            .filter_map(|root| {
                let analysis = self.file_analysis(root)?;

                Some((analysis, analysis.document(file)?))
            })
            .collect()
    }

    pub(super) fn collect_transitive_dependencies(
        self,
        root: SourceFile,
        include: impl Fn(ImportKind) -> bool,
    ) -> FxHashSet<SourceFile> {
        let db = self.workspace.db();
        let mut files: FxHashSet<SourceFile> = FxHashSet::from_iter([root]);
        let mut stack = vec![root];

        while let Some(file) = stack.pop() {
            for &(kind, target) in file.resolved_imports(db) {
                if include(kind) && files.insert(target) {
                    stack.push(target);
                }
            }
        }

        files
    }
}
