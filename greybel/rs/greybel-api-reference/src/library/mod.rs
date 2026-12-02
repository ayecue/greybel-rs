mod function;
mod page;

use std::fmt::Write as _;

pub(crate) use function::LibraryFunction;
use greybel_documents::{SourceFile, Workspace};
use greybel_documents_memory_provider::MemoryProvider;
use greybel_library::Library;
use greybel_type_analyzer::{
    Analysis, Analyzer, Database, Dialect, Query, ScopeId, Site, Type, TypeDefinition, TypeId,
};
pub(crate) use page::LibraryPage;

use crate::protocol::TypeText;

/// A `greybel:` module as the type analyzer reads it from its source: the doc comment that starts the file, the
/// exported functions with their written types and doc comments, and its `type` statements.
pub(crate) struct LibraryModule {
    pub(crate) name: String,
    /// The name the module's code gives its exported value, such as `gfx`.
    pub(crate) binding: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) functions: Vec<LibraryFunction>,
    /// The exported value's type when it has no functions of its own, such as `admin | null`.
    pub(crate) exports: Vec<TypeText>,
    pub(crate) types: Vec<TypeDefinition>,
}

/// Greybel's library modules, analyzed as a program that imports every one of them.
pub(crate) struct LibraryCatalog {
    modules: Vec<LibraryModule>,
}

impl LibraryCatalog {
    const ENTRY_PATH: &str = "library-reference.src";

    pub(crate) fn new() -> Self {
        let mut names: Vec<&str> = Library::public_names().collect();

        names.sort_unstable();

        let mut entry_source = String::new();

        for (index, name) in names.iter().enumerate() {
            let _ = writeln!(
                entry_source,
                "#import {} from \"{}:{name}\"",
                Self::format_import_name(index),
                Library::SCHEME
            );
        }

        let mut provider = MemoryProvider::new();

        provider.insert(Self::ENTRY_PATH, entry_source);

        let entry = MemoryProvider::create_uri(Self::ENTRY_PATH);
        let mut workspace = Workspace::with_database(
            Database::default(),
            Analyzer::document_options(Dialect::GreyScript),
        );

        workspace
            .load(&entry, &provider)
            .expect("Greybel's library modules are in memory");

        let analyzer = Analyzer::new(&workspace);
        let modules = analyzer.analysis(&entry).map_or_else(Vec::new, |analysis| {
            names
                .iter()
                .enumerate()
                .filter_map(|(index, name)| {
                    ModuleReader {
                        workspace: &workspace,
                        analyzer,
                        analysis,
                    }
                    .read(name, &Self::format_import_name(index))
                })
                .collect()
        });

        Self { modules }
    }

    pub(crate) fn modules(&self) -> &[LibraryModule] {
        &self.modules
    }

    fn format_import_name(index: usize) -> String {
        format!("module_{index}")
    }
}

struct ModuleReader<'a> {
    workspace: &'a Workspace<Database>,
    analyzer: Analyzer<'a>,
    analysis: &'a Analysis,
}

impl ModuleReader<'_> {
    fn read(&self, name: &str, import_name: &str) -> Option<LibraryModule> {
        let target = format!("{}:{name}", Library::SCHEME);
        let uri = Library::resolve(&target)?;
        let file = self.workspace.file(&uri)?;
        let document = self.analysis.document(file)?;
        let exports = self.analysis.global_type(import_name)?;
        let mut query = Query::new(self.analysis);
        let mut functions: Vec<LibraryFunction> = query
            .members(exports)
            .into_iter()
            .filter(|member| !member.from_api)
            .filter_map(|member| LibraryFunction::read(&query, &member.name, member.ty))
            .collect();

        functions.sort_by(|a, b| a.name.cmp(&b.name));

        let exported_types = if functions.is_empty() {
            Self::describe_exports(&query, exports)
        } else {
            Vec::new()
        };

        Some(LibraryModule {
            binding: self.find_binding(file, exports),
            description: self.analyzer.file_description(&uri),
            exports: exported_types,
            types: self
                .analysis
                .model()
                .type_definitions()
                .iter()
                .filter(|definition| definition.document == document)
                .cloned()
                .collect(),
            functions,
            name: target,
        })
    }

    fn describe_exports(query: &Query<'_>, exports: TypeId) -> Vec<TypeText> {
        let types = query.types();

        if matches!(types.get(exports), Type::Any | Type::Unknown) {
            return Vec::new();
        }

        let mut variants: Vec<TypeId> = types.variants(exports).collect();

        variants.sort_by_key(|&variant| matches!(types.get(variant), Type::Null));

        variants
            .into_iter()
            .map(|variant| TypeText::from_display(&query.display(variant).to_string()))
            .collect()
    }

    /// The module's top-level variable that stores the exported value.
    fn find_binding(&self, file: SourceFile, exports: TypeId) -> Option<String> {
        let db = self.workspace.db();
        let parse = file.parse(db);
        let ast = parse.ast()?;
        let model = self.analysis.model();
        let function = model.function_at(Site {
            document: self.analysis.document(file)?,
            node: ast.root(),
        })?;

        model
            .variables(ScopeId::Function(function))
            .find(|&(_, variable)| model.slot_type(variable) == exports)
            .map(|(name, _)| name.to_owned())
    }
}
