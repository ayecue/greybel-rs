use std::path::Path;

use duplex_test_support::generated::GeneratedFolder;
use typecast_termbase_greyscript::GreyScriptCodec;
use typecast_termbase_layout::TermbaseLayout;
use typedef_schema::{Schema, TypeKind, VersionHistory};

const RUNTIME_HEADER: &str = "// Generated from typecast-termbase-greyscript by greybel-library's tests (`cargo reman generate`). The termbase
";
const CODEC_HEADER: &str = "// Generated from schemas/terminal-extension by greybel-library's tests (`cargo reman generate`); edit the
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
    let transaction_variants: Vec<String> = variants
        .iter()
        .filter(|variant| variant.tags.has("drawing"))
        .map(|variant| format!("{}: 1", variant.index))
        .collect();
    let transaction_constants = format!(
        "\n// The variant indexes of the `@drawing` commands, which a transaction collects until its `Commit`.\nexport TRANSACTION_COMMANDS = {{{}}}\n",
        transaction_variants.join(", ")
    );
    let artifact = GeneratedFolder::create_greyscript(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "greybel-library",
    );

    artifact.assert_up_to_date(
        "modules/termbase.src",
        format!(
            "{RUNTIME_HEADER}{}\nmodule.exports = termbase\n",
            GreyScriptCodec::RUNTIME
        ),
    );
    artifact.assert_up_to_date(
        "modules/termbase/terminal-extension.src",
        format!("{CODEC_HEADER}{code}{transaction_constants}"),
    );
}
