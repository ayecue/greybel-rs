//! Set `UPDATE_TS=1` to regenerate the modules.

use duplex_ts::{Module, Role};
use greybel_test_support::definition::protocols::{PROTOCOL, create_typescript, load_major};

#[test]
fn should_generate_the_protocol() {
    let major = load_major("io", 1);

    create_typescript("greybel-io-web").assert_up_to_date(
        "src/protocol.generated.ts",
        Module::generate_protocol(major),
    );
}

#[test]
fn should_generate_the_page() {
    let major = load_major("io", 1);

    create_typescript("greybel-io-web").assert_up_to_date(
        "src/page.generated.ts",
        Module::generate_role(major, Role::Provider).with_protocol(PROTOCOL),
    );
}

#[test]
fn should_generate_the_program() {
    let major = load_major("io", 1);

    create_typescript("greybel-io-web").assert_up_to_date(
        "src/program.generated.ts",
        Module::generate_role(major, Role::Client).with_protocol(PROTOCOL),
    );
}
