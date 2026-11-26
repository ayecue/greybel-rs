//! Set `UPDATE_TS=1` when running the tests to regenerate the files.

use duplex_ts::{Module, Role};
use greybel_test_support::definition::protocols::{PROTOCOL, load_major};

use crate::support::ts::{WORKBENCH, create_api_reference_web};

#[test]
fn should_generate_the_protocol() {
    create_api_reference_web().assert_up_to_date(
        "src/protocol.generated.ts",
        Module::generate_protocol(load_major("api-reference", 1)),
    );
}

#[test]
fn should_generate_the_reader() {
    create_api_reference_web().assert_up_to_date(
        "src/reader.generated.ts",
        Module::generate_role(load_major("api-reference", 1), Role::Client).with_protocol(PROTOCOL),
    );
}

#[test]
fn should_generate_the_workbench_protocol() {
    create_api_reference_web().assert_up_to_date(
        "src/workbench.generated.ts",
        Module::generate_protocol(load_major("workbench", 1)),
    );
}

#[test]
fn should_generate_the_workbench_page() {
    create_api_reference_web().assert_up_to_date(
        "src/workbench-page.generated.ts",
        Module::generate_role(load_major("workbench", 1), Role::Client).with_protocol(WORKBENCH),
    );
}

#[test]
fn should_generate_the_workbench_editor() {
    create_api_reference_web().assert_up_to_date(
        "src/workbench-editor.generated.ts",
        Module::generate_role(load_major("workbench", 1), Role::Provider).with_protocol(WORKBENCH),
    );
}
