//! Set `UPDATE_TS=1` to regenerate the module.

use duplex_ts::{Module, Role};
use greybel_test_support::definition::protocols::{PROTOCOL, load_major};

use crate::support::ts::create_terminal_text;

#[test]
fn should_generate_the_protocol() {
    create_terminal_text().assert_up_to_date(
        "src/protocol.generated.ts",
        Module::generate_protocol(load_major("terminal-text", 1)),
    );
}

#[test]
fn should_generate_the_terminal() {
    create_terminal_text().assert_up_to_date(
        "src/terminal.generated.ts",
        Module::generate_role(load_major("terminal-text", 1), Role::Client).with_protocol(PROTOCOL),
    );
}
