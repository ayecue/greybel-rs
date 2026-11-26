use duplex_cs::Module;
use greybel_test_support::definition::protocols::{create_csharp, load_major};

#[test]
fn should_generate_the_test_support_protocol_for_the_plugin() {
    let major = load_major("greyhack-test-support", 1);

    let module = Module::generate_protocol(major, "GreyHackTestSupport.Protocol");

    create_csharp(
        "greyhack-test-support/plugin/Protocol",
        "greyhack-test-support-client",
    )
    .assert_up_to_date("TestSupportProtocol.g.cs", module);
}
