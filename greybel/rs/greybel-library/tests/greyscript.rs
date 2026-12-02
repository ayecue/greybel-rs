use std::path::Path;

use duplex_test_support::generated::GeneratedFolder;
use typecast_binary_layout::BinaryLayout;
use typecast_termbase_greyscript::GreyScriptCodec;
use typedef_schema::{Schema, VersionHistory};

const HEADER: &str = "// Generated from schemas/terminal-extension by greybel-library's tests (`cargo reman generate`); edit the
// schema instead. The terminal extension's commands and responses in the termbase codec: every value is characters
// U+4000 to U+BFFF.
";

#[test]
fn should_generate_the_codec_module() {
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
    let code = GreyScriptCodec::new(&layout, version.version.minor)
        .generate(&["Command"], &["Response"])
        .expect("the schema has only GreyScript-encodable items");

    GeneratedFolder::create_greyscript(Path::new(env!("CARGO_MANIFEST_DIR")), "greybel-library")
        .assert_up_to_date(
            "modules/codec.src",
            format!("{HEADER}{code}\nmodule.exports = termbase\n"),
        );
}
