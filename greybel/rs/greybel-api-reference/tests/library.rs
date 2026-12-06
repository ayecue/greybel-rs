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
    let scene = overview
        .libraries
        .iter()
        .find(|entry| entry.name == "greybel:scene")
        .expect("greybel:scene has a page");

    for (name, module) in [
        ("greybel:scene", None),
        ("Scene", Some("greybel:scene")),
        ("Image", Some("greybel:scene")),
        ("Sprite", Some("greybel:scene")),
        ("Tilemap", Some("greybel:scene")),
        ("ImageColumn", Some("greybel:scene")),
        ("ImageSpan", Some("greybel:scene")),
        ("ImageLine", Some("greybel:scene")),
        ("greybel:terminal", None),
        ("TerminalSize", Some("greybel:terminal")),
        ("greybel:util", None),
        ("Transaction", Some("greybel:util")),
        ("TransactionResult", Some("greybel:util")),
        ("TerminalState", Some("greybel:terminal")),
    ] {
        assert!(libraries.contains(&(name, module)), "{name}: {libraries:?}");
    }

    let image_class = overview
        .libraries
        .iter()
        .find(|entry| entry.name == "Image")
        .expect("Image has a page");

    assert_eq!(
        scene.members,
        [
            "Background",
            "Billboard",
            "Camera",
            "Image",
            "Level",
            "LevelCamera",
            "LevelObject",
            "LitObject",
            "Mesh",
            "Plane",
            "Scene",
            "SceneObject",
            "Screen",
            "Shape",
            "Space",
            "Sprite",
            "Text",
            "Tilemap",
            "Wall",
            "World",
            "encode",
            "palette"
        ]
    );
    assert!(image_class.members.contains(&"columns".to_owned()));
    assert!(image_class.members.contains(&"width".to_owned()));
    assert!(
        !libraries.iter().any(|(name, _)| name.contains("termbase")),
        "{libraries:?}"
    );
}

#[test]
fn should_write_a_module_page_from_its_code_and_doc_comments() {
    let mut harness = Harness::new();

    let (_, sections) = harness.fetch_reference();

    let scene = find_section(&sections, "greybel:scene");
    let columns = find_member(find_section(&sections, "Image"), "columns");
    let MemberKind::Function {
        arguments, returns, ..
    } = &columns.kind
    else {
        panic!("columns is a function");
    };
    let column_types: Vec<String> = arguments[1].types.iter().map(format_type_text).collect();
    let has_name_part = arguments[1].types[0]
        .parts
        .iter()
        .any(|part| matches!(part, TypePart::Name { name } if name == "ImageColumn"));

    assert_eq!(scene.binding.as_deref(), Some("scene"));
    assert!(format_code(&scene.example).contains("#import scene from \"greybel:scene\""));
    assert!(format_code(&scene.example).contains("\tview.show"));
    assert!(
        format_text(&scene.description)
            .starts_with("A terminal scene docked above or below printed lines")
    );
    assert_eq!(arguments[1].name, "columns");
    assert_eq!(column_types, ["list<ImageColumn>"]);
    assert!(has_name_part);
    assert_eq!(
        returns.iter().map(format_type_text).collect::<Vec<_>>(),
        ["null"]
    );
    assert!(format_text(&columns.description).starts_with("Draw vertical strips of"));
    assert!(format_code(&columns.example).contains("screen.columns(wall, columns)"));
}

#[test]
fn should_write_the_declared_types_of_a_module() {
    let mut harness = Harness::new();

    let (_, sections) = harness.fetch_reference();

    let column = find_section(&sections, "ImageColumn");
    let size = find_section(&sections, "TerminalSize");
    let width = find_member(size, "width");

    assert_eq!(
        column.alias.as_ref().map(format_type_text).as_deref(),
        Some("[number, number, number, number, number, number, number]")
    );
    assert!(format_text(&column.description).starts_with("Image.columns entry"));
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

    let blit = harness.search("scene.image.blit", &[]);
    let span = harness.search("imagespan", &[]);
    let codec = harness.search("codec", &[]);

    assert!(
        blit.members
            .iter()
            .any(|path| path.owner == "Image" && path.name == "blit"),
        "{:?}",
        blit.members
    );
    assert_eq!(span.types, ["ImageSpan"]);
    assert!(codec.types.is_empty(), "{:?}", codec.types);
}

#[test]
fn should_write_a_module_page_as_markdown_with_its_binding() {
    let reference = ApiReference::instance();
    let scene = reference
        .sections()
        .iter()
        .find(|section| section.name == "greybel:scene")
        .expect("a greybel:scene section");
    let types: Vec<&str> = reference
        .module_sections("greybel:scene")
        .map(|section| section.name.as_str())
        .collect();
    let class = reference
        .sections()
        .iter()
        .find(|section| section.name == "Image")
        .expect("an Image section");
    let markdown = scene.to_markdown("greyscript");
    let class_markdown = class.to_markdown("greyscript");

    assert!(markdown.starts_with("# greybel:scene\n"), "{markdown}");
    assert!(
        markdown.contains("## `scene.palette(colors: list<string>): null`"),
        "{markdown}"
    );
    assert!(
        class_markdown
            .contains("## `Image.columns(source: Image, columns: list<ImageColumn>): null`"),
        "{class_markdown}"
    );
    assert_eq!(
        types,
        [
            "Background",
            "Billboard",
            "Camera",
            "Image",
            "Level",
            "LevelCamera",
            "LevelObject",
            "LitObject",
            "Mesh",
            "Plane",
            "Scene",
            "SceneObject",
            "Screen",
            "Shape",
            "Space",
            "Sprite",
            "Text",
            "Tilemap",
            "Wall",
            "World",
            "ImageColumn",
            "ImageSpan",
            "ImageLine",
            "ScenePoint"
        ]
    );
}

#[test]
fn should_write_a_class_page_with_its_fields_and_methods() {
    let mut harness = Harness::new();

    let (_, sections) = harness.fetch_reference();

    let scene = find_section(&sections, "Scene");
    let screen = find_section(&sections, "Screen");
    let image = find_section(&sections, "Image");
    let names: Vec<&str> = scene
        .members
        .iter()
        .map(|member| member.name.as_str())
        .collect();
    let create = find_member(scene, "create");
    let width = find_member(scene, "width");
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
    assert!(names.contains(&"show") && names.contains(&"camera"));
    assert!(
        screen
            .members
            .iter()
            .any(|member| member.name == "add_sprite")
    );
    assert!(!names.contains(&"constructor"), "{names:?}");
    assert_eq!(create.tags, ["static"]);
    assert_eq!(reserve.tags, ["static"]);
    assert!(find_member(scene, "show").tags.is_empty());
    assert_eq!(
        argument_names,
        ["x", "y", "width", "height", "scale", "background"]
    );
    assert!(arguments[4].optional);
    assert_eq!(
        returns.iter().map(format_type_text).collect::<Vec<_>>(),
        ["Scene"]
    );
    assert!(matches!(
        &width.kind,
        MemberKind::Value { r#type } if format_type_text(r#type) == "number"
    ));
    assert!(
        format_text(&scene.description)
            .starts_with("Terminal 2D scene with integer width × height scene pixels")
    );
    assert!(format_code(&scene.example).contains("scene.Scene.create(0, 0, 320, 200, 2)"));
    assert!(
        format_text(&find_member(image, "id").description).starts_with("Images take ids from 1 up"),
        "{:?}",
        find_member(image, "id").description
    );
}
