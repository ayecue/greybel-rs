//! Set `UPDATE_TS=1` when running `cargo test -p duplex-core` to regenerate the TypeScript files.

use std::path::Path;

use duplex_test_support::conformance::resolve_definition_path;
use duplex_test_support::generated::load_major;
use duplex_ts::{Module, Role};

use crate::support::ts::{CALCULATOR_PROTOCOL, CORE, assert_protocol_modules, typescript};

#[test]
fn should_generate_the_calculator_modules_for_the_ts_tests() {
    let major = load_major(resolve_definition_path("calculator"), 1);

    assert_protocol_modules(
        "calculator",
        major,
        [(Role::Client, "client"), (Role::Provider, "provider")],
    );
}

#[test]
fn should_generate_the_calculator_2_and_its_migration_for_the_ts_tests() {
    let (older, newer) = (
        load_major(resolve_definition_path("calculator"), 1),
        load_major(resolve_definition_path("calculator"), 2),
    );

    typescript("test").assert_up_to_date(
        "calculator.v2.generated.ts",
        Module::generate_protocol(newer).with_core(CORE),
    );
    typescript("test").assert_up_to_date(
        "calculator.v2.provider.generated.ts",
        Module::generate_role(newer, Role::Provider)
            .with_core(CORE)
            .with_protocol("./calculator.v2.generated.js"),
    );
    typescript("test").assert_up_to_date(
        "calculator.migration.generated.ts",
        Module::generate_migration(
            older,
            newer,
            CALCULATOR_PROTOCOL,
            "./calculator.v2.generated.js",
        )
        .with_core(CORE),
    );
}

#[test]
fn should_generate_the_login_modules_for_the_ts_tests() {
    let major = load_major(resolve_definition_path("login"), 1);

    assert_protocol_modules(
        "login",
        major,
        [(Role::Client, "member"), (Role::Provider, "service")],
    );
}

#[test]
fn should_generate_the_vault_modules_for_the_ts_tests() {
    let major = load_major(resolve_definition_path("vault"), 1);

    assert_protocol_modules(
        "vault",
        major,
        [(Role::Client, "asker"), (Role::Provider, "keeper")],
    );
}

#[test]
fn should_generate_the_legacy_server_for_the_ts_tests() {
    let major = load_major(resolve_definition_path("legacy"), 1);

    typescript("test").assert_up_to_date(
        "legacy.server.generated.ts",
        Module::generate_role(major, Role::Provider).with_core(CORE),
    );
}

#[test]
fn should_generate_the_layout_types_for_the_ts_tests() {
    let major = load_major(resolve_definition_path("layouts"), 1);

    typescript("test").assert_up_to_date(
        "layouts.generated.ts",
        Module::generate_types(major).with_core(CORE),
    );
}

#[test]
fn should_generate_the_sensor_for_the_ts_tests() {
    let major = load_major(resolve_definition_path("tags"), 1);

    typescript("test").assert_up_to_date(
        "sensor.generated.ts",
        Module::generate_protocol(major).with_core(CORE),
    );
}

#[test]
fn should_generate_the_packages_own_definitions() {
    let major = load_major(Path::new(env!("DUPLEX")).join("core"), 1);

    typescript("src").assert_up_to_date("definition.generated.ts", Module::generate_types(major));
}
