use std::path::Path;

use duplex_test_support::generated::GeneratedFolder;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_transpiler::{BuildMode, TranspileOptions, UglifyOptions};
use typecast_termbase_greyscript::GreyScriptCodec;
use typecast_termbase_layout::TermbaseLayout;
use typedef_schema::{Schema, VersionHistory};

use crate::support::build_with_provider;

const CODEC_HEADER: &str = "// Generated from schemas/deploy by greybel-deploy's tests (`cargo reman generate`); edit the schema instead.
// The deploy script's commands and responses in the termbase codec.
#import termbase from \"greybel:termbase\"

";
const SCRIPT_HEADER: &str =
    "// Generated from script/main.src by greybel-deploy's tests (`cargo reman generate`).\n";
const CODEC: &str = "/script/codec.src";
const MAIN: &str = "/script/main.src";

#[test]
fn should_generate_the_deploy_script() {
    let folder = Path::new(env!("SCHEMAS")).join("deploy");
    let history = VersionHistory::<Schema>::load(&folder).expect("schemas/deploy loads");
    let version = history.latest().expect("a version");
    let layout = TermbaseLayout::new(&version.definition, &version.additions)
        .expect("the deploy schema has a termbase layout");
    let codec = format!(
        "{CODEC_HEADER}{}",
        GreyScriptCodec::new(&layout, version.version.minor)
            .generate(&["Response", "Progress"], &["Command"])
            .expect("the schema has only GreyScript-encodable items")
    );
    let provider: MemoryProvider = [
        (CODEC, codec.as_str()),
        (MAIN, include_str!("../script/main.src")),
    ]
    .into_iter()
    .collect();
    let options = greybel_bundler::BuildOptions {
        transpile: TranspileOptions {
            mode: BuildMode::Uglify(UglifyOptions::default()),
            ..TranspileOptions::default()
        },
        ..greybel_bundler::BuildOptions::default()
    };
    let output =
        build_with_provider(options, &provider, &[MAIN]).expect("the deploy script builds");
    let generated =
        GeneratedFolder::create_greyscript(Path::new(env!("CARGO_MANIFEST_DIR")), "greybel-deploy");

    generated.assert_up_to_date("script/codec.src", codec);
    generated.assert_up_to_date(
        "script/script.src",
        format!("{SCRIPT_HEADER}{}\n", output.files[0].code),
    );
}
