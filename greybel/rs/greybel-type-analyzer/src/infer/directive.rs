use greybel_core::{NodeId, NodeKind};
use greybel_documents::ImportKind;
use greybel_symbols::names::{EXPORTS, MODULE};

use super::Inference;
use crate::diagnostic::DiagnosticKind;
use crate::model::{DocumentIndex, KeyRef, MapId, MapOrigin};
use crate::types::TypeId;

impl Inference<'_> {
    pub(crate) fn dependency(&self, node: NodeId) -> Option<(ImportKind, DocumentIndex)> {
        self.program
            .document(self.position.document)
            .dependencies
            .get(&node)
            .copied()
    }

    pub(crate) fn infer_dependency(&mut self, node: NodeId) -> Option<TypeId> {
        let (kind, target) = self.dependency(node)?;

        if !kind.runs_code() {
            return None;
        }

        if kind == ImportKind::NativeImport
            && self.position.is_native_import
            && !self.is_at_head(node)
        {
            self.report(
                DiagnosticKind::MisplacedImportCode,
                node,
                "Place this \"import_code\" at the start of the file; the build moves it to the entry file before this file's code.".to_owned(),
            );
        }

        let top_level = self.program.top_level_scope(target);
        let module = (kind == ImportKind::Import).then(|| {
            let map = self.model.insert_map(MapOrigin::Module(target));

            self.object_type(map)
        });

        if self.pass.visits.documents.insert(target) {
            let previous = (self.position.document, self.position.scope);
            // Modules have isolated flow state; only their side effects propagate to importers.
            let importer = module.map(|_| self.flow.enter_body());

            self.position.document = target;
            if kind == ImportKind::Import {
                self.position.scope = top_level;
            }

            if let Some(module) = module {
                let slot = self.model.insert_variable(top_level, MODULE);

                self.widen(slot, module);
                self.flow
                    .unassign_variables(&self.model, top_level, &[slot]);
            }

            let body = self.ast().body();

            let previous_native_import = self.position.is_native_import;

            self.position.is_native_import |= kind == ImportKind::NativeImport;
            self.flow.begin_side_effect(module.map(|_| top_level));
            self.infer_block(body);
            self.position.is_native_import = previous_native_import;
            (self.position.document, self.position.scope) = previous;

            let side_effect = self.end_document_side_effect(target);

            if let Some(importer) = importer {
                self.flow.exit_body(importer);
                self.flow.apply_side_effect(
                    &self.program,
                    &self.model,
                    self.position.scope,
                    &side_effect,
                );
            }
        } else if matches!(kind, ImportKind::Include | ImportKind::Import)
            && let Some(side_effect) = self.document_side_effect(target)
        {
            // Includes rerun their code; modules run once at an import site that inference cannot determine.
            self.flow.apply_side_effect(
                &self.program,
                &self.model,
                self.position.scope,
                &side_effect,
            );
        }

        let module = module?;

        Some(self.lookup().member_type(module, KeyRef::String(EXPORTS)))
    }

    /// Creates the `module.exports` map shared by a module's includes.
    pub(crate) fn insert_exports_map(&mut self) {
        let name = self.model.insert_name(MODULE);
        let module = match self.resolve_variable(name) {
            Some(slot) => self.model.slot_type(slot),
            None => self.builtin_type(MODULE).unwrap_or(TypeId::ANY),
        };
        let modules: Vec<(MapId, DocumentIndex)> = self
            .types
            .object_maps(module)
            .filter_map(|map| match self.model.map(map).origin {
                MapOrigin::Module(document) => Some((map, document)),
                _ => None,
            })
            .collect();

        for (module, document) in modules {
            let exports = self.model.insert_map(MapOrigin::Exports(document));
            let exports_type = self.object_type(exports);
            let slot = self.model.insert_entry(module, KeyRef::String(EXPORTS));

            self.widen(slot, exports_type);
        }
    }

    fn is_at_head(&self, node: NodeId) -> bool {
        let ast = self.ast();
        let body = ast.body();
        let Some(position) = body.iter().position(|&statement| statement == node) else {
            return false;
        };

        body[..position].iter().all(|&statement| {
            matches!(
                ast.kind(statement),
                NodeKind::ImportCode(_) | NodeKind::Noop(_)
            )
        })
    }

    pub(crate) fn infer_directive(&mut self, node: NodeId) -> TypeId {
        let ast = self.ast();

        match ast.kind(node) {
            NodeKind::Import(import) => {
                let exports = self.infer_dependency(node).unwrap_or(TypeId::ANY);

                if let Some(name) = self.identifier_name(import.name) {
                    let slot = self.model.insert_variable(self.position.scope, name);

                    self.widen(slot, exports);
                    self.flow.add_assignment(self.position.scope, slot);
                    self.flow.state.assign(slot, exports);
                    self.add_definition(import.name, &[slot]);

                    self.register_node_type(import.name, exports);
                }

                for &binding in ast.list(import.bindings) {
                    self.infer_statement(binding);
                }

                TypeId::NULL
            }
            NodeKind::Include(_) | NodeKind::ImportCode(_) => {
                self.infer_dependency(node);

                TypeId::NULL
            }
            NodeKind::Envar(_) | NodeKind::Inject(_) | NodeKind::File(_) => TypeId::STRING,
            NodeKind::Line(_) => TypeId::NUMBER,
            _ => TypeId::NULL,
        }
    }
}
