use greybel_api_reference::ApiReference;

use crate::support::Harness;
use crate::support::reader::{MemberKind, TypePart};
use crate::support::reference::{
    find_member, find_section, format_code, format_text, format_type_text,
};

#[test]
fn should_list_each_module_with_the_types_it_declares_in_the_libraries_tab() {
    let mut harness = Harness::new();

    let (overview, _) = harness.fetch_reference();

    let libraries: Vec<(&str, Option<&str>)> = overview
        .libraries
        .iter()
        .map(|entry| (entry.name.as_str(), entry.module.as_deref()))
        .collect();
    let canvas = overview
        .libraries
        .iter()
        .find(|entry| entry.name == "greybel:canvas")
        .expect("greybel:canvas has a page");

    for (name, module) in [
        ("greybel:canvas", None),
        ("CanvasColumn", Some("greybel:canvas")),
        ("CanvasSpan", Some("greybel:canvas")),
        ("CanvasLine", Some("greybel:canvas")),
        ("greybel:terminal", None),
        ("TerminalSize", Some("greybel:terminal")),
        ("greybel:util", None),
        ("GreybelUtil", Some("greybel:util")),
    ] {
        assert!(libraries.contains(&(name, module)), "{name}: {libraries:?}");
    }

    assert!(canvas.members.contains(&"columns".to_owned()));
    assert!(
        !libraries
            .iter()
            .any(|(name, _)| name.contains("codec") || *name == "termbase"),
        "{libraries:?}"
    );
}

#[test]
fn should_write_a_module_page_from_its_code_and_doc_comments() {
    let mut harness = Harness::new();

    let (_, sections) = harness.fetch_reference();

    let canvas = find_section(&sections, "greybel:canvas");
    let columns = find_member(canvas, "columns");
    let MemberKind::Function {
        arguments, returns, ..
    } = &columns.kind
    else {
        panic!("columns is a function");
    };
    let column_types: Vec<String> = arguments[2].types.iter().map(format_type_text).collect();
    let is_named = arguments[2].types[0]
        .parts
        .iter()
        .any(|part| matches!(part, TypePart::Name { name } if name == "CanvasColumn"));

    assert_eq!(canvas.binding.as_deref(), Some("gfx"));
    assert!(format_code(&canvas.example).contains("#import gfx from \"greybel:canvas\""));
    assert!(format_code(&canvas.example).contains("\tgfx.present(1)"));
    assert!(format_text(&canvas.description).starts_with("Pixel graphics in a canvas region"));
    assert_eq!(arguments[2].name, "columns");
    assert_eq!(column_types, ["list<CanvasColumn>", "list<string>"]);
    assert!(is_named);
    assert_eq!(
        returns.iter().map(format_type_text).collect::<Vec<_>>(),
        ["null"]
    );
    assert!(format_text(&columns.description).starts_with(
        "Draws vertical strips of an image in one command, such as a raycaster's walls."
    ));
    assert!(format_code(&columns.example).contains("gfx.columns(1, 10, columns)"));
}

#[test]
fn should_write_the_declared_types_of_a_module() {
    let mut harness = Harness::new();

    let (_, sections) = harness.fetch_reference();

    let column = find_section(&sections, "CanvasColumn");
    let size = find_section(&sections, "TerminalSize");
    let width = find_member(size, "width");

    assert_eq!(
        column.alias.as_ref().map(format_type_text).as_deref(),
        Some("[number, number, number, number, number]")
    );
    assert!(format_text(&column.description).starts_with("One strip of gfx.columns"));
    assert!(matches!(
        &width.kind,
        MemberKind::Value { r#type } if format_type_text(r#type) == "number"
    ));
    assert_eq!(format_text(&width.description), "Pixels.");
}

#[test]
fn should_move_greybel_classes_from_the_api_to_the_admin_module() {
    let mut harness = Harness::new();

    let (overview, sections) = harness.fetch_reference();

    let admin = find_section(&sections, "greybel:admin");
    let exports: Vec<String> = admin.exports.iter().map(format_type_text).collect();

    for class in ["admin", "adminComputer", "adminNetwork"] {
        assert!(
            !overview.contents.iter().any(|entry| entry.name == class),
            "{class} is in the API tab"
        );
        assert!(
            overview.libraries.iter().any(
                |entry| entry.name == class && entry.module.as_deref() == Some("greybel:admin")
            ),
            "{class} is not on greybel:admin's page"
        );
    }

    assert!(!overview.tags.contains(&"greybel".to_owned()));
    assert_eq!(exports, ["admin", "null"]);
    assert!(
        find_member(find_section(&sections, "admin"), "tick")
            .tags
            .contains(&"greybel".to_owned())
    );
}

#[test]
fn should_find_library_functions_types_and_bindings() {
    let mut harness = Harness::new();

    let blit = harness.search("gfx.blit", &[]);
    let span = harness.search("canvasspan", &[]);
    let codec = harness.search("codec", &[]);

    assert!(
        blit.members
            .iter()
            .any(|path| path.owner == "greybel:canvas" && path.name == "blit"),
        "{:?}",
        blit.members
    );
    assert_eq!(span.types, ["CanvasSpan"]);
    assert!(codec.types.is_empty(), "{:?}", codec.types);
}

#[test]
fn should_write_a_module_page_as_markdown_with_its_binding() {
    let reference = ApiReference::instance();
    let canvas = reference
        .sections()
        .iter()
        .find(|section| section.name == "greybel:canvas")
        .expect("a greybel:canvas section");
    let types: Vec<&str> = reference
        .module_sections("greybel:canvas")
        .map(|section| section.name.as_str())
        .collect();
    let markdown = canvas.to_markdown("greyscript");

    assert!(markdown.starts_with("# greybel:canvas\n"), "{markdown}");
    assert!(
        markdown.contains("## `gfx.columns(canvas: number, image: number, columns: list<CanvasColumn> | list<string>): null`"),
        "{markdown}"
    );
    assert_eq!(types, ["CanvasColumn", "CanvasSpan", "CanvasLine"]);
}
