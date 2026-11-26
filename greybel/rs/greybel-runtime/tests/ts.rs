//! Set `UPDATE_TS=1` to regenerate the modules.

use duplex_ts::{Module, Role};
use greybel_test_support::definition::protocols::{PROTOCOL, create_typescript, load_major};

#[test]
fn should_generate_the_protocol() {
    let major = load_major("runtime", 1);

    create_typescript("greybel-runtime").assert_up_to_date(
        "src/protocol.generated.ts",
        Module::generate_protocol(major),
    );
}

#[test]
fn should_generate_the_editor() {
    let major = load_major("runtime", 1);

    create_typescript("greybel-runtime").assert_up_to_date(
        "src/editor.generated.ts",
        Module::generate_role(major, Role::Client).with_protocol(PROTOCOL),
    );
}
