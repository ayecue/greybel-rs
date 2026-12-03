use std::path::Path;

use duplex_test_support::generated::GeneratedFolder;
use typecast_termbase_greyscript::GreyScriptCodec;
use typecast_termbase_layout::TermbaseLayout;
use typedef_schema::{Schema, TypeKind, VersionHistory};

const RUNTIME_HEADER: &str = "// Generated from typecast-termbase-greyscript by greybel-library's tests (`cargo reman generate`). The termbase
// codec's helpers that every schema's codec imports: unit lists are characters U+4000 to U+BFFF.
";
const CODEC_HEADER: &str = "// Generated from schemas/terminal-extension by greybel-library's tests (`cargo reman generate`); edit the
// schema instead. The terminal extension's commands and responses in the termbase codec.
#import termbase from \"greybel:termbase\"

";

#[test]
fn should_generate_the_termbase_modules() {
    let folder = Path::new(env!("SCHEMAS")).join("terminal-extension");
    let history =
        VersionHistory::<Schema>::load(&folder).expect("schemas/terminal-extension loads");
    let version = history.latest().expect("a version");
    let layout = TermbaseLayout::new(&version.definition, &version.additions)
        .expect("the terminal extension has a termbase layout");
    let code = GreyScriptCodec::new(&layout, version.version.minor)
        .generate(&["Command"], &["Response"])
        .expect("the schema has only GreyScript-encodable items");
    let Some(TypeKind::Union(variants)) = version
        .definition
        .find_declaration("Command")
        .map(|declaration| &declaration.kind)
    else {
        panic!("the terminal extension has a union Command");
    };
    let drawing: Vec<String> = variants
        .iter()
        .filter(|variant| variant.tags.has("drawing"))
        .map(|variant| format!("{}: 1", variant.index))
        .collect();
    let drawing = format!(
        "\n// The variant indexes of the `@drawing` commands, which a transaction collects until its `Commit`.\nexport DRAWING_COMMANDS = {{{}}}\n",
        drawing.join(", ")
    );
    let generated = GeneratedFolder::create_greyscript(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "greybel-library",
    );

    generated.assert_up_to_date(
        "modules/termbase.src",
        format!(
            "{RUNTIME_HEADER}{}\nmodule.exports = termbase\n",
            GreyScriptCodec::RUNTIME
        ),
    );
    generated.assert_up_to_date(
        "modules/termbase/terminal-extension.src",
        format!("{CODEC_HEADER}{code}{drawing}"),
    );
}
