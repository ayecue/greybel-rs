use greybel_documents::{ImportKind, ModuleGraph, ModuleId};
use rustc_hash::FxHashSet;

use super::output::{Output, Part, PendingOutput};
use super::template::{HEADER, MODULE, Template, emit_boilerplate, emit_multiline_string_function};
use crate::emit::{ConstantTable, EmitFlags, EmitState, Emitter};
use crate::error::Result;
use crate::names::{Charset, NameTable};
use crate::options::TranspileOptions;

pub(super) struct Bundler<'a, E> {
    emitter: E,
    graph: &'a ModuleGraph,
    options: &'a TranspileOptions,
    template: Template,
    namespaces: Vec<String>,
    constants: ConstantTable,
    emitted_native_imports: FxHashSet<ModuleId>,
    wrapper_modules: FxHashSet<ModuleId>,
}

impl<'a, E: Emitter> Bundler<'a, E> {
    pub(super) fn new(
        mut emitter: E,
        graph: &'a ModuleGraph,
        options: &'a TranspileOptions,
    ) -> Result<Self> {
        let template = Template::new(emit_boilerplate(&mut emitter, MODULE, options)?);

        Ok(Self {
            emitter,
            graph,
            options,
            template,
            namespaces: module_namespaces(graph, options.obfuscation),
            constants: ConstantTable::from_asts(graph.ids().map(|id| &*graph.module(id).ast)),
            emitted_native_imports: FxHashSet::default(),
            wrapper_modules: FxHashSet::default(),
        })
    }

    pub(super) fn build_outputs(mut self, entry_module: ModuleId) -> Result<Vec<Output>> {
        let graph = self.graph;
        let native_imports = graph.native_imports(entry_module);
        let main_modules = self.wrap_modules(entry_module)?;
        let native_modules = native_imports
            .iter()
            .map(|&native_module| self.wrap_modules(native_module))
            .collect::<Result<Vec<_>>>()?;
        let has_modules =
            !main_modules.is_empty() || native_modules.iter().any(|parts| !parts.is_empty());
        let header =
            Part::without_origins(emit_boilerplate(&mut self.emitter, HEADER, self.options)?);
        let multiline_string = emit_multiline_string_function(
            &mut self.emitter,
            graph.dependency_order(entry_module).into_iter(),
            self.options,
        )?;

        let mut output = PendingOutput::default();

        if let Some(function) = multiline_string {
            output.push(&Part::without_origins(function));
        }

        let preamble = self.emitter.preamble(&EmitState::from_module(
            graph,
            &self.namespaces,
            entry_module,
            self.options,
        ));

        for line in preamble {
            output.push(&Part::without_origins(line));
        }

        if has_modules {
            output.push(&header);
        }

        for module in &main_modules {
            output.push(module);
        }

        output.push(&self.emit_module(entry_module)?);

        let mut outputs = vec![output.finish(graph.module(entry_module).uri.clone(), graph)];

        for (&native_module, parts) in native_imports.iter().zip(&native_modules) {
            let mut output = PendingOutput::default();

            for part in parts {
                output.push(part);
            }

            output.push(&self.emit_module(native_module)?);
            outputs.push(output.finish(graph.module(native_module).uri.clone(), graph));
        }

        Ok(outputs)
    }

    fn wrap_modules(&mut self, root: ModuleId) -> Result<Vec<Part>> {
        let mut parts = Vec::new();

        self.collect(root, root, &mut parts)?;

        Ok(parts)
    }

    fn collect(&mut self, root: ModuleId, id: ModuleId, parts: &mut Vec<Part>) -> Result<()> {
        if self.wrapper_modules.contains(&id) {
            return Ok(());
        }

        let graph = self.graph;
        let module = graph.module(id);

        if id != root && module.is_imported() {
            self.wrapper_modules.insert(id);

            let code = self.emit_module(id)?;

            parts.push(self.template.fill(&self.namespaces[id.index()], &code));
        }

        for edge in module.dependencies() {
            if edge.kind != ImportKind::NativeImport {
                self.collect(root, edge.module, parts)?;
            }
        }

        Ok(())
    }

    fn emit_module(&mut self, id: ModuleId) -> Result<Part> {
        let state = EmitState::from_module(self.graph, &self.namespaces, id, self.options)
            .with_constants(&self.constants);
        let mut state =
            state.with_emitted_native_imports(std::mem::take(&mut self.emitted_native_imports));
        let root = state.ast().root();
        let result = self.emitter.emit(&mut state, root, EmitFlags::default());
        let (output, native_imports) = state.into_parts();

        self.emitted_native_imports = native_imports;
        result?;

        let origins = output.origins().to_vec();

        Ok(Part::new(self.emitter.finish(output), &origins))
    }
}

fn module_namespaces(graph: &ModuleGraph, obfuscation: bool) -> Vec<String> {
    let mut name_table = NameTable::new(Charset::build_module_charset(obfuscation).chars());

    graph
        .ids()
        .map(|id| {
            let label = graph.module(id).uri.slash_label();

            name_table.create(&label).unwrap_or(&label).to_owned()
        })
        .collect()
}
