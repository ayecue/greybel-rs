mod call_hierarchy;
mod code_actions;
mod compare;
mod completion;
mod hover;
mod imports;
mod navigation;
mod ranges;
mod rename;
mod signature;
mod symbols;
mod text;

pub use call_hierarchy::{CallHierarchyCall, CallHierarchyItem};
pub use code_actions::CodeAction;
pub(crate) use compare::NameComparison;
pub use completion::{CompletionItem, CompletionItemKind};
use greybel_core::{Ast, NodeId, NodeKind, Span};
pub use hover::{Hover, HoverKind};
pub(crate) use imports::{ImportTarget, RelativePath};
pub use navigation::Location;
pub use ranges::{ColorInformation, Fold, FoldKind, InlayHint, InlayHintKind, InlayHintOptions};
pub use rename::{TextEdit, WorkspaceEdit};
pub use signature::{ParameterInformation, SignatureHelp};
pub use symbols::{DocumentSymbol, SymbolKind, WorkspaceSymbol};
use text::SourceText;

use crate::analysis::{Analysis, Query};
use crate::model::{DocumentIndex, ScopeId, Site, SlotId};
use crate::types::{FunctionRef, Type, TypeId};

pub(crate) struct Context<'a> {
    ast: &'a Ast,
    analysis: &'a Analysis,
    document: DocumentIndex,
    offset: u32,
}

impl<'a> Context<'a> {
    pub(crate) fn new(
        ast: &'a Ast,
        analysis: &'a Analysis,
        document: DocumentIndex,
        offset: u32,
    ) -> Self {
        Self {
            ast,
            analysis,
            document,
            offset,
        }
    }

    fn source_text(&self) -> SourceText<'a> {
        SourceText::new(self.ast.source())
    }

    fn scope(&self) -> ScopeId {
        let model = self.analysis.model();
        let mut best: Option<(Span, ScopeId)> = None;

        for function in model.functions() {
            let site = model.function(function).site;

            if site.document != self.document {
                continue;
            }

            let span = self.ast.span(site.node);
            let inside = span.start <= self.offset && self.offset <= span.end;
            let narrower = best.is_none_or(|(candidate, _)| {
                span.end - span.start < candidate.end - candidate.start
            });

            if inside && narrower {
                best = Some((span, ScopeId::Function(function)));
            }
        }

        best.map_or(ScopeId::Global, |(_, scope)| scope)
    }

    fn is_reference(&self, node: NodeId) -> bool {
        matches!(
            self.ast.kind(node),
            NodeKind::Identifier(_) | NodeKind::Member(_) | NodeKind::Index(_)
        )
    }

    fn typed_node_at_end(
        &self,
        end: u32,
        accept: impl Fn(NodeId) -> bool,
    ) -> Option<(NodeId, TypeId)> {
        self.ast
            .path_at(end.saturating_sub(1))
            .into_iter()
            .rev()
            .find_map(|node| {
                let ends_here = self.ast.span(node).end == end && accept(node);

                ends_here.then(|| Some((node, self.analysis.node_type(self.document, node)?)))?
            })
    }

    fn resolve_variable_type(
        &self,
        query: &mut Query<'_>,
        scope: ScopeId,
        name: &str,
    ) -> Option<TypeId> {
        let model = self.analysis.model();

        match model.resolve_variable(scope, name) {
            Some(slot) => Some(model.slot_type(slot)),
            None => query.general_function_type(name),
        }
    }

    fn chain_type(&self, query: &mut Query<'_>, end: u32, invoke: bool) -> Option<TypeId> {
        let names = self.source_text().member_chain_before(end as usize)?;
        let (first, remainder) = names.split_first()?;
        let mut ty = self.resolve_variable_type(query, self.scope(), first)?;

        for name in remainder {
            let value = query.invocation_type(ty);

            ty = query.member_type(value, name);
        }

        Some(if invoke {
            query.invocation_type(ty)
        } else {
            ty
        })
    }

    pub(crate) fn referenced_slots(&self) -> Option<(NodeId, &'a [SlotId])> {
        let references = self.analysis.references();

        self.ast
            .path_at(self.offset)
            .into_iter()
            .rev()
            .find_map(|node| {
                let slots = references.slots(Site {
                    document: self.document,
                    node,
                });

                (!slots.is_empty()).then_some((node, slots))
            })
    }

    /// [`Self::referenced_slots`], plus the `module.exports` member slots when the node is the variable of an
    /// `export` statement, so the references include the member accesses of importing files.
    pub(crate) fn referenced_slots_with_exports(&self) -> Option<(NodeId, Vec<SlotId>)> {
        let (node, slots) = self.referenced_slots()?;
        let mut slots = slots.to_vec();

        Self::add_export_member_slots(
            self.ast,
            self.analysis,
            Site {
                document: self.document,
                node,
            },
            &mut slots,
        );

        Some((node, slots))
    }

    /// Adds the slots of the `module.exports.<name>` member that an `export` statement assigns from the variable
    /// at `variable`.
    pub(crate) fn add_export_member_slots(
        ast: &Ast,
        analysis: &Analysis,
        variable: Site,
        slots: &mut Vec<SlotId>,
    ) {
        let member = ast.body().iter().find_map(|&statement| {
            let NodeKind::Export(export) = ast.kind(statement) else {
                return None;
            };
            let NodeKind::Assignment(assignment) = ast.kind(export.assignment) else {
                return None;
            };

            if assignment.variable != variable.node {
                return None;
            }

            let &exports_assignment = ast.list(export.statements).last()?;
            let NodeKind::Assignment(exports_assignment) = ast.kind(exports_assignment) else {
                return None;
            };
            let NodeKind::Member(member) = ast.kind(exports_assignment.variable) else {
                return None;
            };

            Some([exports_assignment.variable, member.identifier])
        });
        let references = analysis.references();

        for node in member.into_iter().flatten() {
            for &slot in references.slots(Site {
                document: variable.document,
                node,
            }) {
                if !slots.contains(&slot) {
                    slots.push(slot);
                }
            }
        }
    }

    pub(crate) fn singleton_entry_slots(&self) -> Vec<SlotId> {
        let types = self.analysis.types();
        let model = self.analysis.model();
        let function = self
            .ast
            .path_at(self.offset)
            .into_iter()
            .rev()
            .find_map(|node| self.analysis.node_type(self.document, node));
        let Some(&Type::Function(FunctionRef::Api(function))) = function.map(|ty| types.get(ty))
        else {
            return Vec::new();
        };

        model
            .singleton_type(function)
            .and_then(|ty| types.object_map(ty))
            .map(|map| model.map(map).entries.values().copied().collect())
            .unwrap_or_default()
    }
}
