mod links;
mod location;
mod type_definition;

use greybel_core::{Ast, ColumnSettings, NodeId, Position, Range};
use greybel_documents::{SourceFile, Uri};
pub(crate) use links::ImportFlow;
pub use location::Location;
use rustc_hash::FxHashSet;

use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::annotation::{type_name_at, type_name_uses};
use crate::ide::Context;
use crate::model::{DocumentIndex, Site, SlotId, TypeNameId, TypeNameKind};

#[derive(Debug, Default)]
pub(crate) struct ReferenceSet {
    pub(crate) locations: Vec<Location>,
    pub(crate) sites: FxHashSet<(SourceFile, NodeId)>,
}

impl<'w> Analyzer<'w> {
    #[must_use]
    pub fn definition(&self, uri: &Uri, position: Position) -> Vec<Location> {
        if let Some(location) = self.import_definition(uri, position) {
            return vec![location];
        }

        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Vec::new();
        };

        if let Some(span) = type_name_at(ast, offset) {
            return self.type_name_definitions(file, ast.slice(span));
        }

        let mut locations = Vec::new();

        for (analysis, document) in self.analyses_of(file) {
            let context = Context::new(ast, analysis, document, offset);
            let slots = match context.referenced_slots() {
                Some((_, slots)) => slots.to_vec(),
                None => context.singleton_entry_slots(),
            };
            let references = analysis.references();
            let sites = slots
                .iter()
                .flat_map(|&slot| references.definition_sites(slot).iter().copied())
                .collect();

            locations.extend(self.locations(analysis, sites));
        }

        Self::sort_locations(locations)
    }

    fn type_name_definitions(self, file: SourceFile, name: &str) -> Vec<Location> {
        let db = self.workspace().db();
        let mut locations = Vec::new();

        for (_, analysis, document) in self.entry_analyses(file) {
            let scope = analysis.model().type_scope();
            let Some(id) = scope.find(document, name) else {
                continue;
            };
            let declaration = scope.get(id);
            let Some(target) = analysis.documents().get(declaration.document as usize) else {
                continue;
            };
            let Some(target_ast) = target.parse(db).ast() else {
                continue;
            };

            locations.push(Location {
                uri: target.uri(db).clone(),
                range: target_ast
                    .lines()
                    .range(declaration.span, ColumnSettings::default()),
            });
        }

        Self::sort_locations(locations)
    }

    #[must_use]
    pub fn definition_origin(&self, uri: &Uri, position: Position) -> Option<Range> {
        if let Some(range) = self.import_path_range(uri, position) {
            return Some(range);
        }

        let (file, ast, offset) = self.locate(uri, position)?;

        self.analyses_of(file)
            .into_iter()
            .find_map(|(analysis, document)| {
                let (node, _) = Context::new(ast, analysis, document, offset).referenced_slots()?;

                Some(ast.lines().range(ast.span(node), ColumnSettings::default()))
            })
    }

    #[must_use]
    pub fn references(&self, uri: &Uri, position: Position) -> Vec<Location> {
        Self::sort_locations(
            self.reference_set(uri, position, ImportFlow::Value)
                .locations,
        )
    }

    pub(crate) fn reference_set(
        self,
        uri: &Uri,
        position: Position,
        flow: ImportFlow,
    ) -> ReferenceSet {
        let mut set = ReferenceSet::default();
        let Some((file, _, offset)) = self.locate(uri, position) else {
            return set;
        };
        let db = self.workspace().db();
        let mut places = vec![(file, offset)];
        let mut analysis_list: Vec<&Analysis> = Vec::new();
        let mut next = 0;

        while let Some(&(file, offset)) = places.get(next) {
            next += 1;

            let Some(ast) = file.parse(db).ast() else {
                continue;
            };

            for (analysis, document) in self.analyses_of(file) {
                if analysis_list
                    .iter()
                    .any(|&previous| std::ptr::eq(previous, analysis))
                {
                    continue;
                }

                let Some(slots) = self.start_slots(analysis, document, ast, offset) else {
                    continue;
                };

                analysis_list.push(analysis);

                let slots = self.link_slots(analysis, slots, flow);
                let references = analysis.references();
                let sites: Vec<Site> = references
                    .find_referring_sites(&slots)
                    .filter(|&site| !self.is_synthetic(analysis, site))
                    .collect();

                set.sites.extend(sites.iter().filter_map(|site| {
                    Some((
                        *analysis.documents().get(site.document as usize)?,
                        site.node,
                    ))
                }));
                set.locations.extend(self.locations(analysis, sites));
                set.locations
                    .extend(self.class_name_locations(analysis, &slots));

                let definitions = slots
                    .iter()
                    .flat_map(|&slot| references.definition_sites(slot).iter().copied());

                for place in definitions.filter_map(|site| self.site_location(analysis, site)) {
                    if !places.contains(&place) {
                        places.push(place);
                    }
                }
            }
        }

        set
    }

    /// Class names in type annotations resolve to the class's slots.
    pub(crate) fn start_slots(
        self,
        analysis: &Analysis,
        document: DocumentIndex,
        ast: &Ast,
        offset: u32,
    ) -> Option<Vec<SlotId>> {
        if let Some(span) = type_name_at(ast, offset) {
            let scope = analysis.model().type_scope();
            let id = scope.find_kind(document, ast.slice(span), TypeNameKind::Class)?;

            return self.class_slots(analysis, id);
        }

        Context::new(ast, analysis, document, offset)
            .referenced_slots()
            .map(|(_, slots)| slots.to_vec())
    }

    fn class_slots(self, analysis: &Analysis, id: TypeNameId) -> Option<Vec<SlotId>> {
        let declaration = analysis.model().type_scope().get(id);
        let file = analysis.documents().get(declaration.document as usize)?;
        let ast = file.parse(self.workspace().db()).ast()?;
        let context = Context::new(ast, analysis, declaration.document, declaration.span.start);

        context.referenced_slots().map(|(_, slots)| slots.to_vec())
    }

    fn class_name_locations(self, analysis: &Analysis, slots: &[SlotId]) -> Vec<Location> {
        let db = self.workspace().db();
        let scope = analysis.model().type_scope();
        let mut locations = Vec::new();

        for (id, declaration) in scope.iter() {
            let is_referenced = declaration.kind == TypeNameKind::Class
                && self
                    .class_slots(analysis, id)
                    .is_some_and(|class| class.iter().any(|slot| slots.contains(slot)));

            if !is_referenced {
                continue;
            }

            for (index, file) in analysis.documents().iter().enumerate() {
                let (Ok(viewer), Some(ast)) =
                    (DocumentIndex::try_from(index), file.parse(db).ast())
                else {
                    continue;
                };

                if scope.find(viewer, &declaration.name) != Some(id) {
                    continue;
                }

                locations.extend(
                    type_name_uses(ast, &declaration.name)
                        .into_iter()
                        .map(|span| Location {
                            uri: file.uri(db).clone(),
                            range: ast.lines().range(span, ColumnSettings::default()),
                        }),
                );
            }
        }

        locations
    }

    pub(crate) fn is_synthetic(self, analysis: &Analysis, site: Site) -> bool {
        analysis
            .documents()
            .get(site.document as usize)
            .and_then(|file| file.parse(self.workspace().db()).ast())
            .is_some_and(|ast| ast.span(site.node).is_empty())
    }

    fn site_location(self, analysis: &Analysis, site: Site) -> Option<(SourceFile, u32)> {
        let file = *analysis.documents().get(site.document as usize)?;
        let ast = file.parse(self.workspace().db()).ast()?;

        Some((file, ast.span(site.node).start))
    }

    fn locations(self, analysis: &Analysis, sites: Vec<Site>) -> Vec<Location> {
        let db = self.workspace().db();

        sites
            .into_iter()
            .filter_map(|site| {
                let file = *analysis.documents().get(site.document as usize)?;
                let ast = file.parse(db).ast()?;

                Some(Location {
                    uri: file.uri(db).clone(),
                    range: ast
                        .lines()
                        .range(ast.span(site.node), ColumnSettings::default()),
                })
            })
            .collect()
    }
}
