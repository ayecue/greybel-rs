use std::path::Path;

use duplex_test_support::generated::GeneratedFolder;
use typecast_binary_layout::BinaryLayout;
use typecast_termbase_greyscript::GreyScriptCodec;
use typedef_schema::{Schema, VersionHistory};

const RUNTIME_HEADER: &str = "// Generated from typecast-termbase-greyscript by greybel-library's tests (`cargo reman generate`). The termbase
// codec's helpers that every schema's codec inherits: every value is characters U+4000 to U+BFFF.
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
    let layout = BinaryLayout::with_flag_width(
        &version.definition,
        &version.additions,
        version.encoding_revision,
        GreyScriptCodec::FLAG_WIDTH,
    )
    .expect("a supported encoding revision");
    let code = GreyScriptCodec::new(&layout, version.version.minor, "terminal_extension")
        .generate(&["Command"], &["Response"])
        .expect("the schema has only GreyScript-encodable items");
    let generated =
        GeneratedFolder::create_greyscript(Path::new(env!("CARGO_MANIFEST_DIR")), "greybel-library");

    generated.assert_up_to_date(
        "modules/termbase.src",
        format!(
            "{RUNTIME_HEADER}{}\nmodule.exports = termbase\n",
            GreyScriptCodec::RUNTIME
        ),
    );
    generated.assert_up_to_date(
        "modules/termbase/terminal-extension.src",
        format!("{CODEC_HEADER}{code}\nmodule.exports = terminal_extension\n"),
    );
}
