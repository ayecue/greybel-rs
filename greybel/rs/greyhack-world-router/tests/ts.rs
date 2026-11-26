//! Set `UPDATE_TS=1` to regenerate the module.

use duplex_ts::Module;
use greybel_test_support::definition::protocols::{create_typescript, load_major};

#[test]
fn should_generate_the_protocol() {
    create_typescript("greyhack-world-operations").assert_up_to_date(
        "src/protocol.generated.ts",
        Module::generate_protocol(load_major("world", 1)),
    );
}
