mod class;
mod function;
mod page;

use std::fmt::Write as _;

pub(crate) use class::{LibraryClass, LibraryField};
pub(crate) use function::LibraryFunction;
use greybel_documents::{SourceFile, Workspace};
use greybel_documents_memory_provider::MemoryProvider;
use greybel_library::Library;
use greybel_type_analyzer::{
    Analysis, Analyzer, Database, Dialect, Query, ScopeId, Site, Type, TypeDefinition, TypeId,
};
pub(crate) use page::LibraryPage;

use crate::protocol::TypeText;

pub(crate) struct LibraryModule {
    pub(crate) name: String,
    /// The name the module's code gives its exported value, such as `gfx`.
    pub(crate) binding: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) examples: Vec<String>,
    pub(crate) functions: Vec<LibraryFunction>,
    /// The exported values that aren't functions, such as the class `Canvas` or the enum `DockSide`.
    pub(crate) values: Vec<LibraryField>,
    pub(crate) classes: Vec<LibraryClass>,
    /// The exported value's type when it has no functions or values of its own, such as `admin | null`.
    pub(crate) exports: Vec<TypeText>,
    pub(crate) types: Vec<TypeDefinition>,
}

/// Analyzed as a program that imports every module.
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
        let db = self.workspace.db();
        let parse = file.parse(db);
        let mut functions = Vec::new();
        let mut values = Vec::new();
        let mut classes = Vec::new();

        for member in query.members(exports) {
            if member.from_api {
                continue;
            }

            if let Some(function) = LibraryFunction::read(&query, &member.name, member.ty) {
                functions.push(function);
            } else if let Some(class) = parse
                .ast()
                .and_then(|ast| LibraryClass::read(&mut query, ast, &member.name, member.ty))
            {
                values.push(LibraryField {
                    types: vec![TypeText::from_name(&class.name)],
                    name: member.name,
                    description: None,
                    is_static: false,
                });
                classes.push(class);
            } else {
                values.push(LibraryField {
                    types: LibraryFunction::describe(&query, member.ty),
                    name: member.name,
                    description: None,
                    is_static: false,
                });
            }
        }

        functions.sort_by(|a, b| a.name.cmp(&b.name));
        values.sort_by(|a, b| a.name.cmp(&b.name));
        classes.sort_by(|a, b| a.name.cmp(&b.name));

        let exported_types = if functions.is_empty() && values.is_empty() {
            Self::describe_exports(&query, exports)
        } else {
            Vec::new()
        };

        let documentation = self.analyzer.file_documentation(&uri).unwrap_or_default();

        Some(LibraryModule {
            binding: Library::binding(&uri)
                .map(str::to_owned)
                .or_else(|| self.find_binding(file, exports)),
            description: documentation.description,
            examples: documentation.examples,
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
            values,
            classes,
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
