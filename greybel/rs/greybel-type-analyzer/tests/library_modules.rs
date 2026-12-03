use greybel_documents_memory_provider::MemoryProvider;
use greybel_library::Library;
use greybel_type_analyzer::{Analyzer, Database, DiagnosticOptions, Dialect, Severity, Workspace};

/// With the diagnostics a project has by default.
#[test]
fn should_analyze_every_module_without_warnings() {
    let program = Library::public_names()
        .map(|name| {
            let binding = Library::resolve(&format!("greybel:{name}"))
                .and_then(|uri| Library::binding(&uri))
                .expect("a binding");

            format!("#import {binding} from \"greybel:{name}\"")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let provider = MemoryProvider::from_iter([("/main.src", program.as_str())]);
    let entry = MemoryProvider::create_uri("/main.src");
    let mut workspace = Workspace::with_database(
        Database::default(),
        Analyzer::document_options(Dialect::GreyScript),
    );

    workspace.load(&entry, &provider).expect("the modules load");

    let analyzer = Analyzer::new(&workspace);
    let problems: Vec<String> = Library::names()
        .flat_map(|name| {
            let uri = Library::resolve(&format!("greybel:{name}")).expect("a module");

            assert!(workspace.file(&uri).is_some(), "greybel:{name} is loaded");

            DiagnosticOptions::default()
                .apply(analyzer.all_program_diagnostics(&uri, std::slice::from_ref(&entry)))
                .into_iter()
                .filter(|diagnostic| {
                    matches!(diagnostic.severity, Severity::Error | Severity::Warning)
                })
                .map(move |diagnostic| {
                    format!(
                        "greybel:{name}:{}:{}: {}",
                        diagnostic.range.start.line + 1,
                        diagnostic.range.start.character + 1,
                        diagnostic.message
                    )
                })
        })
        .collect();

    assert_eq!(problems, Vec::<String>::new());
}
