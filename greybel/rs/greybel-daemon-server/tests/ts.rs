//! Generates the TypeScript daemon protocol modules. Set `UPDATE_TS=1` when running
//! `cargo test -p greybel-daemon-server` to regenerate them.

use duplex_ts::{Module, Role};
use greybel_test_support::definition::protocols::{PROTOCOL, create_typescript, load_major};

#[test]
fn should_generate_the_protocol() {
    let major = load_major("daemon", 1);

    create_typescript("greybel-daemon-client").assert_up_to_date(
        "src/protocol.generated.ts",
        Module::generate_protocol(major),
    );
}

#[test]
fn should_generate_the_client() {
    let major = load_major("daemon", 1);

    create_typescript("greybel-daemon-client").assert_up_to_date(
        "src/client.generated.ts",
        Module::generate_role(major, Role::Client).with_protocol(PROTOCOL),
    );
}

#[test]
fn should_generate_the_host_protocol() {
    let major = load_major("daemon-host", 1);

    create_typescript("greybel-daemon-client").assert_up_to_date(
        "src/host-protocol.generated.ts",
        Module::generate_protocol(major),
    );
}

#[test]
fn should_generate_the_host_admin() {
    let major = load_major("daemon-host", 1);

    create_typescript("greybel-daemon-client").assert_up_to_date(
        "src/host-admin.generated.ts",
        Module::generate_role(major, Role::Client).with_protocol("./host-protocol.generated.js"),
    );
}
