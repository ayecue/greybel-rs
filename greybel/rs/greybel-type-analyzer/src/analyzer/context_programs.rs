use std::cmp::Reverse;
use std::rc::Rc;

use greybel_core::syntax::{Assignment, Call};
use greybel_core::{Ast, NodeId, NodeKind};
use greybel_documents::{ImportKind, SourceFile, Uri};
use indexmap::IndexSet;
use rustc_hash::{FxBuildHasher, FxHashMap, FxHashSet};

use super::Analyzer;
use super::name_index::{NameIndex, TypeSourceSet};
use crate::analysis::Analysis;
use crate::diagnostic::DiagnosticKind;
use crate::member_access::MemberAccess;
use crate::model::{DocumentIndex, Site};
use crate::types::{Type, TypeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TypeTarget {
    Receiver,
    Value,
}

pub(crate) struct ContextSearch<'w> {
    analyzer: Analyzer<'w>,
    /// Files already covered by analyzed programs, skipped as search roots.
    covered_files: FxHashSet<SourceFile>,
    importers: FxHashMap<Uri, Vec<Uri>>,
    program_importers: FxHashMap<Uri, Vec<Uri>>,
    dependency_cache: FxHashMap<SourceFile, Rc<FxHashSet<SourceFile>>>,
    assignment_or_call_cache: FxHashMap<(SourceFile, String), Option<bool>>,
    name_indices: FxHashMap<SourceFile, NameIndex<'w>>,
}

impl<'w> Analyzer<'w> {
    pub(crate) const MAX_CONTEXT_PROGRAMS: usize = 16;

    pub(crate) fn find_in_context<T>(
        self,
        file: SourceFile,
        offset: u32,
        target: TypeTarget,
        mut find: impl FnMut(&'w Analysis, DocumentIndex) -> Option<T>,
    ) -> Option<T> {
        ContextSearch::new(self, FxHashSet::default())
            .find_roots(self.file_analysis(file)?, file, offset, target)
            .into_iter()
            .take(Self::MAX_CONTEXT_PROGRAMS)
            .find_map(|root| {
                let analysis = self.file_analysis(root)?;

                find(analysis, analysis.document(file)?)
            })
    }

    /// Names whose resolution can give a type to the unresolved node at `offset` of `file`.
    fn find_context_names(
        self,
        analysis: &Analysis,
        file: SourceFile,
        offset: u32,
        target: TypeTarget,
    ) -> FxHashSet<String> {
        let mut names = FxHashSet::default();
        let (Some(ast), Some(document)) = (
            file.parse(self.workspace.db()).ast(),
            analysis.document(file),
        ) else {
            return names;
        };
        let path = ast.path_at(offset);
        let value = match target {
            TypeTarget::Receiver => path.iter().rev().find_map(|&node| {
                let access = MemberAccess::from_node(ast, node)?;
                let key = ast.span(access.key);

                (key.start <= offset && offset <= key.end).then_some(access.base)
            }),
            TypeTarget::Value => path.last().map(|&node| {
                // For a member access, use the member expression node rather than its key node.
                let member = path.iter().rev().nth(1).copied().filter(|&parent| {
                    matches!(ast.kind(parent), NodeKind::Member(member) if member.identifier == node)
                });

                member.unwrap_or(node)
            }),
        };
        let Some(value) =
            value.filter(|&value| Self::is_type_unresolved(analysis, document, value))
        else {
            return names;
        };

        if let Some(variable) = Self::collect_chain_names(ast, value, &mut names) {
            let range = Self::range(ast, ast.span(variable));
            let is_unresolved = analysis.diagnostics(document).iter().any(|diagnostic| {
                diagnostic.kind == DiagnosticKind::UnresolvedReference && diagnostic.range == range
            });

            if let Some(name) = ast.name(variable).filter(|_| is_unresolved) {
                return FxHashSet::from_iter([name.to_owned()]);
            }
        }

        names.extend(Self::find_untyped_parameter_functions(
            ast, analysis, document, &path,
        ));
        names.extend(
            analysis
                .diagnostics(document)
                .iter()
                .filter(|diagnostic| {
                    matches!(
                        diagnostic.kind,
                        DiagnosticKind::UnresolvedReference | DiagnosticKind::InvalidAnnotation
                    )
                })
                .filter_map(|diagnostic| Self::text_in(ast, diagnostic.range))
                .filter(|text| text.chars().all(|c| c.is_alphanumeric() || c == '_'))
                .map(str::to_owned),
        );

        names
    }

    fn is_type_unresolved(analysis: &Analysis, document: DocumentIndex, node: NodeId) -> bool {
        let types = analysis.types();

        analysis.node_type(document, node).is_none_or(|ty| {
            types.variants(ty).all(|variant| {
                variant == TypeId::NULL
                    || matches!(
                        types.get(variant),
                        Type::Unknown | Type::Any | Type::Never | Type::TypeParameter { .. }
                    )
            })
        })
    }

    /// Adds member names along a chain to `names` and returns its base identifier, if any.
    fn collect_chain_names(
        ast: &Ast,
        mut node: NodeId,
        names: &mut FxHashSet<String>,
    ) -> Option<NodeId> {
        loop {
            node = match ast.kind(node) {
                NodeKind::Identifier(_) => return Some(node),
                NodeKind::Parenthesis(parenthesis) => parenthesis.expression,
                NodeKind::Call(call) => call.base,
                NodeKind::Member(_) | NodeKind::Index(_) => {
                    let access = MemberAccess::from_node(ast, node)?;

                    names.extend(access.name_text(ast).map(String::from));

                    access.base
                }
                _ => return None,
            };
        }
    }

    /// Names of functions in `path` with a parameter lacking a `@param` type, whose calls can type it.
    fn find_untyped_parameter_functions(
        ast: &Ast,
        analysis: &Analysis,
        document: DocumentIndex,
        path: &[NodeId],
    ) -> Vec<String> {
        let model = analysis.model();

        path.iter()
            .filter_map(|&node| {
                let NodeKind::Function(function) = ast.kind(node) else {
                    return None;
                };
                let data = model.function(model.function_at(Site { document, node })?);
                let has_untyped_parameter = data.parameters.iter().any(|parameter| {
                    data.doc
                        .as_ref()
                        .and_then(|doc| doc.param(&parameter.name))
                        .is_none_or(|param| param.ty.is_none())
                });

                if !has_untyped_parameter {
                    return None;
                }

                let NodeKind::Assignment(assignment) = ast.kind(function.assignment?) else {
                    return None;
                };

                match MemberAccess::from_node(ast, assignment.variable) {
                    Some(access) => access.name_text(ast).map(String::from),
                    None => ast.name(assignment.variable).map(str::to_owned),
                }
            })
            .collect()
    }
}

impl<'w> ContextSearch<'w> {
    pub(crate) fn new(analyzer: Analyzer<'w>, covered_files: FxHashSet<SourceFile>) -> Self {
        Self {
            analyzer,
            covered_files,
            importers: analyzer.importers(ImportKind::is_dependency),
            program_importers: analyzer.importers(ImportKind::runs_code),
            dependency_cache: FxHashMap::default(),
            assignment_or_call_cache: FxHashMap::default(),
            name_indices: FxHashMap::default(),
        }
    }

    pub(crate) fn find_dependent_roots(
        &self,
        files: &[SourceFile],
        searched_roots: &IndexSet<SourceFile, FxBuildHasher>,
    ) -> Vec<SourceFile> {
        self.find_dependents(files)
            .into_iter()
            .filter(|root| !searched_roots.contains(root))
            .collect()
    }

    /// Roots from `other_roots` whose uncovered dependencies can link `sources` to an owner, at most `limit`.
    pub(crate) fn find_type_source_roots(
        &mut self,
        other_roots: Vec<SourceFile>,
        sources: &[TypeSourceSet],
        limit: usize,
    ) -> Vec<SourceFile> {
        let candidate_sources: Vec<&TypeSourceSet> = sources
            .iter()
            .filter(|sources| {
                !sources.owners.is_empty()
                    && (!sources.assigned_names.is_empty() || !sources.callee_names.is_empty())
            })
            .collect();

        if candidate_sources.is_empty() || limit == 0 {
            return Vec::new();
        }

        let owner_needles: Vec<String> = candidate_sources
            .iter()
            .flat_map(|sources| sources.owners.iter())
            .map(|owner| owner.replace('"', "\"\""))
            .collect();
        let db = self.analyzer.workspace.db();
        let mut program_files: FxHashSet<SourceFile> = FxHashSet::default();
        let mut roots = Vec::new();

        for root in other_roots {
            if program_files.contains(&root) {
                continue;
            }

            let files: Vec<SourceFile> = self
                .dependencies(root)
                .difference(&self.covered_files)
                .copied()
                .collect();
            let has_owner_name = files.iter().any(|file| {
                file.text(db).as_ref().is_some_and(|text| {
                    owner_needles
                        .iter()
                        .any(|needle| text.contains(needle.as_str()))
                })
            });

            if !has_owner_name {
                continue;
            }

            for &file in &files {
                self.name_indices.entry(file).or_insert_with(|| {
                    file.parse(db)
                        .ast()
                        .map(|ast| NameIndex::new(ast))
                        .unwrap_or_default()
                });
            }

            let indices: Vec<&NameIndex<'_>> = files
                .iter()
                .filter_map(|file| self.name_indices.get(file))
                .collect();

            if candidate_sources
                .iter()
                .any(|sources| NameIndex::can_reach(&indices, sources))
            {
                program_files.extend(self.analyzer.collect_program_files(root));
                roots.push(root);
            }

            if roots.len() == limit {
                break;
            }
        }

        roots
    }

    /// Candidate program roots that could type the unresolved node at `offset` of `file`, even without the name.
    pub(crate) fn find_roots(
        &mut self,
        analysis: &Analysis,
        file: SourceFile,
        offset: u32,
        target: TypeTarget,
    ) -> Vec<SourceFile> {
        let dependents = self.find_dependents(&[file]);

        if dependents.is_empty() {
            return Vec::new();
        }

        let names = self
            .analyzer
            .find_context_names(analysis, file, offset, target);

        if names.is_empty() {
            return Vec::new();
        }

        let own_dependencies = self.dependencies(file);
        let mut candidates: Vec<(SourceFile, bool, usize)> = Vec::new();

        for root in dependents {
            let dependencies = self.dependencies(root);
            let checks: Vec<bool> = names
                .iter()
                .filter_map(|name| {
                    dependencies
                        .difference(&own_dependencies)
                        .filter_map(|&file| self.is_assigned_or_called(file, name))
                        .reduce(|a, b| a || b)
                })
                .collect();

            if !checks.is_empty() {
                candidates.push((root, checks.contains(&true), checks.len()));
            }
        }

        candidates.sort_by_key(|&(_, has_assignment, count)| (!has_assignment, Reverse(count)));

        let mut program_files: FxHashSet<SourceFile> = FxHashSet::default();
        let mut roots = Vec::new();

        for (root, ..) in candidates {
            if !program_files.contains(&root) {
                program_files.extend(self.analyzer.collect_program_files(root));
                roots.push(root);
            }
        }

        roots
    }

    pub(crate) fn dependencies(&mut self, root: SourceFile) -> Rc<FxHashSet<SourceFile>> {
        let analyzer = self.analyzer;

        Rc::clone(self.dependency_cache.entry(root).or_insert_with(|| {
            Rc::new(analyzer.collect_transitive_dependencies(root, ImportKind::is_dependency))
        }))
    }

    /// Transitive importers of `files` outside `covered_files`, entry files (not run by another file) first.
    fn find_dependents(&self, files: &[SourceFile]) -> Vec<SourceFile> {
        let workspace = self.analyzer.workspace;
        let mut uris: Vec<&Uri> = files.iter().map(|file| file.uri(workspace.db())).collect();
        let mut visited_uris: FxHashSet<&Uri> = uris.iter().copied().collect();
        let mut next = 0;

        while let Some(&uri) = uris.get(next) {
            next += 1;

            for importer in self.importers.get(uri).into_iter().flatten() {
                if visited_uris.insert(importer) {
                    uris.push(importer);
                }
            }
        }

        let (roots, others): (Vec<&Uri>, Vec<&Uri>) = uris
            .into_iter()
            .skip(files.len())
            .partition(|uri| !self.program_importers.contains_key(*uri));

        roots
            .into_iter()
            .chain(others)
            .filter_map(|uri| workspace.file(uri))
            .filter(|file| !self.covered_files.contains(file))
            .collect()
    }

    /// `None` if `file` doesn't use `name`.
    fn is_assigned_or_called(&mut self, file: SourceFile, name: &str) -> Option<bool> {
        let key = (file, name.to_owned());

        if let Some(&value) = self.assignment_or_call_cache.get(&key) {
            return value;
        }

        let assignment_or_call = self.analyzer.can_use_name(file, name).then(|| {
            file.parse(self.analyzer.workspace.db())
                .ast()
                .is_some_and(|ast| {
                    ast.nodes().iter().any(|(_, node)| match &node.kind {
                        NodeKind::Assignment(Assignment {
                            variable: target, ..
                        })
                        | NodeKind::Call(Call { base: target, .. }) => {
                            ast.name(*target) == Some(name)
                        }
                        _ => false,
                    })
                })
        });

        self.assignment_or_call_cache
            .insert(key, assignment_or_call);

        assignment_or_call
    }
}
