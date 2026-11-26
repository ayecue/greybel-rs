use duplex_cs::Module;
use duplex_protocol::Definition;
use duplex_test_support::conformance::resolve_definition_path;
use duplex_test_support::generated::load_major;
use typedef_schema::{Version, VersionHistory};

#[test]
fn should_generate_the_calculator() {
    let major = load_major(resolve_definition_path("calculator"), 1);

    let module = Module::generate_protocol(major, "Duplex.Tests.Calculator").to_string();

    assert!(
        module.contains("public sealed class CalculatorChannel : global::Duplex.ProviderChannel"),
        "{module}"
    );
}

#[test]
#[should_panic(expected = "has a handshake")]
fn should_refuse_a_protocol_with_a_handshake() {
    let major = load_major(resolve_definition_path("login"), 1);

    let _ = Module::generate_protocol(major, "Duplex.Tests.Login");
}

#[test]
#[should_panic(expected = "has the name of a type its payload names")]
fn should_refuse_a_variant_named_as_its_payload_type() {
    let source = "use core 1.0;\nprotocol P = \"p\" {\n    provider Server {\n        message Request { value: Reply }\n    }\n    client User {}\n}\nunion Reply {\n    Text(Text),\n}\nstruct Text {\n    text: string,\n}\n";
    let versions = VersionHistory::<Definition>::from_sources("p", &[(Version::new(1, 0), source)])
        .expect("the definition loads");

    let _ = Module::generate_types(versions.find_major(1).expect("major 1"), "Tests").to_string();
}
