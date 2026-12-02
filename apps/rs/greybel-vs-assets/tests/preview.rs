//! Set `UPDATE_TS=1` when running the tests to regenerate the files.

use duplex_test_support::generated::GeneratedFolder;
use duplex_ts::{Module, Role};
use greybel_test_support::definition::protocols::load_major;

use crate::support::resolve_greybel_vs_folder;

const PROTOCOL: &str = "./protocol.generated.js";

fn create_preview_folder() -> GeneratedFolder {
    GeneratedFolder::create_typescript(
        resolve_greybel_vs_folder().join("src/preview"),
        "greybel-vs-assets",
    )
}

#[test]
fn should_generate_the_preview_protocol() {
    create_preview_folder().assert_up_to_date(
        "protocol.generated.ts",
        Module::generate_protocol(load_major("preview", 1)),
    );
}

#[test]
fn should_generate_the_preview_editor() {
    create_preview_folder().assert_up_to_date(
        "editor.generated.ts",
        Module::generate_role(load_major("preview", 1), Role::Provider).with_protocol(PROTOCOL),
    );
}

#[test]
fn should_generate_the_preview_page() {
    create_preview_folder().assert_up_to_date(
        "page.generated.ts",
        Module::generate_role(load_major("preview", 1), Role::Client).with_protocol(PROTOCOL),
    );
}
