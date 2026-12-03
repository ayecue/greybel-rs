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
        ("Canvas", Some("greybel:canvas")),
        ("Image", Some("greybel:canvas")),
        ("CanvasColumn", Some("greybel:canvas")),
        ("CanvasSpan", Some("greybel:canvas")),
        ("CanvasLine", Some("greybel:canvas")),
        ("greybel:terminal", None),
        ("TerminalSize", Some("greybel:terminal")),
        ("greybel:util", None),
        ("Transaction", Some("greybel:util")),
        ("TransactionResult", Some("greybel:util")),
        ("TerminalState", Some("greybel:terminal")),
    ] {
        assert!(libraries.contains(&(name, module)), "{name}: {libraries:?}");
    }

    let canvas_class = overview
        .libraries
        .iter()
        .find(|entry| entry.name == "Canvas")
        .expect("Canvas has a page");

    assert_eq!(
        canvas.members,
        ["Canvas", "Image", "LightTable", "encode", "palette"]
    );
    assert!(canvas_class.members.contains(&"columns".to_owned()));
    assert!(canvas_class.members.contains(&"width".to_owned()));
    assert!(
        !libraries.iter().any(|(name, _)| name.contains("termbase")),
        "{libraries:?}"
    );
}

#[test]
fn should_write_a_module_page_from_its_code_and_doc_comments() {
    let mut harness = Harness::new();

    let (_, sections) = harness.fetch_reference();

    let canvas = find_section(&sections, "greybel:canvas");
    let columns = find_member(find_section(&sections, "Canvas"), "columns");
    let MemberKind::Function {
        arguments, returns, ..
    } = &columns.kind
    else {
        panic!("columns is a function");
    };
    let column_types: Vec<String> = arguments[1].types.iter().map(format_type_text).collect();
    let is_named = arguments[1].types[0]
        .parts
        .iter()
        .any(|part| matches!(part, TypePart::Name { name } if name == "CanvasColumn"));

    assert_eq!(canvas.binding.as_deref(), Some("gfx"));
    assert!(format_code(&canvas.example).contains("#import gfx from \"greybel:canvas\""));
    assert!(format_code(&canvas.example).contains("\tview.show"));
    assert!(format_text(&canvas.description).starts_with("Pixel graphics in a canvas region"));
    assert_eq!(arguments[1].name, "columns");
    assert_eq!(column_types, ["list<CanvasColumn>"]);
    assert!(is_named);
    assert_eq!(
        returns.iter().map(format_type_text).collect::<Vec<_>>(),
        ["null"]
    );
    assert!(format_text(&columns.description).starts_with(
        "Draws vertical strips of an image in one command, such as a raycaster's walls."
    ));
    assert!(format_code(&columns.example).contains("view.columns(wall, columns)"));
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
        Some("[number, number, number, number, number, number, number]")
    );
    assert!(format_text(&column.description).starts_with("One strip of Canvas.columns"));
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

    let blit = harness.search("gfx.canvas.blit", &[]);
    let span = harness.search("canvasspan", &[]);
    let codec = harness.search("codec", &[]);

    assert!(
        blit.members
            .iter()
            .any(|path| path.owner == "Canvas" && path.name == "blit"),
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
    let class = reference
        .sections()
        .iter()
        .find(|section| section.name == "Canvas")
        .expect("a Canvas section");
    let markdown = canvas.to_markdown("greyscript");
    let class_markdown = class.to_markdown("greyscript");

    assert!(markdown.starts_with("# greybel:canvas\n"), "{markdown}");
    assert!(
        markdown.contains("## `gfx.palette(colors: list<string>): null`"),
        "{markdown}"
    );
    assert!(
        class_markdown
            .contains("## `Canvas.columns(image: Image, columns: list<CanvasColumn>): null`"),
        "{class_markdown}"
    );
    assert_eq!(
        types,
        [
            "Canvas",
            "Image",
            "LightTable",
            "CanvasColumn",
            "CanvasSpan",
            "CanvasLine"
        ]
    );
}

#[test]
fn should_write_a_class_page_with_its_fields_and_methods() {
    let mut harness = Harness::new();

    let (_, sections) = harness.fetch_reference();

    let canvas = find_section(&sections, "Canvas");
    let image = find_section(&sections, "Image");
    let names: Vec<&str> = canvas
        .members
        .iter()
        .map(|member| member.name.as_str())
        .collect();
    let create = find_member(canvas, "create");
    let width = find_member(canvas, "width");
    let reserve = find_member(image, "reserve");
    let MemberKind::Function {
        arguments, returns, ..
    } = &create.kind
    else {
        panic!("create is a function");
    };
    let argument_names: Vec<&str> = arguments
        .iter()
        .map(|argument| argument.name.as_str())
        .collect();

    assert_eq!(names[0], "create");
    assert!(names.contains(&"blit") && names.contains(&"show") && names.contains(&"id"));
    assert!(!names.contains(&"constructor"), "{names:?}");
    assert_eq!(create.tags, ["static"]);
    assert_eq!(reserve.tags, ["static"]);
    assert!(find_member(canvas, "show").tags.is_empty());
    assert_eq!(argument_names, ["x", "y", "width", "height", "scale"]);
    assert!(arguments[4].optional);
    assert_eq!(
        returns.iter().map(format_type_text).collect::<Vec<_>>(),
        ["Canvas"]
    );
    assert!(matches!(
        &width.kind,
        MemberKind::Value { r#type } if format_type_text(r#type) == "number"
    ));
    assert!(format_text(&canvas.description).starts_with("A canvas: width × height canvas pixels"));
    assert!(format_code(&canvas.example).contains("gfx.Canvas.create(0, 0, 320, 200, 2)"));
    assert!(
        format_text(&find_member(image, "id").description).starts_with("Images take ids from 1 up"),
        "{:?}",
        find_member(image, "id").description
    );
}
