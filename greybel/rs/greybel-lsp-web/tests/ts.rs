//! Set `UPDATE_TS=1` when running the tests to regenerate the files.

use duplex_ts::{Module, Role};
use greybel_test_support::definition::protocols::{PROTOCOL, create_typescript, load_major};

#[test]
fn should_generate_the_protocol() {
    let major = load_major("language-server", 1);

    create_typescript("greybel-lsp-web").assert_up_to_date(
        "src/protocol.generated.ts",
        Module::generate_protocol(major),
    );
}

#[test]
fn should_generate_the_client() {
    let major = load_major("language-server", 1);

    create_typescript("greybel-lsp-web").assert_up_to_date(
        "src/client.generated.ts",
        Module::generate_role(major, Role::Client).with_protocol(PROTOCOL),
    );
}
