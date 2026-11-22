//! Generates the TypeScript driver's conformance protocol; set `UPDATE_TS=1` to rewrite it.

use duplex_test_support::conformance::resolve_definition_path;
use duplex_test_support::generated::{GeneratedFolder, load_major};
use duplex_ts::{Module, Role};

#[test]
fn should_generate_the_user_of_the_calculator_for_the_ts_tests() {
    let major = load_major(resolve_definition_path("calculator"), 1);
    let files = GeneratedFolder::create_typescript_package("duplex-driver-websocket", "test");

    let module = Module::generate_role(major, Role::Client);

    files.assert_up_to_date("calculator.client.generated.ts", module);
}
