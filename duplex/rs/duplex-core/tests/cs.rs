//! Set `UPDATE_CS=1` when running `cargo test -p duplex-core --test main cs::` to regenerate the C# files in `duplex/dotnet/duplex-core`.

use std::path::Path;

use duplex_cs::Module;
use duplex_test_support::conformance::resolve_definition_path;
use duplex_test_support::generated::load_major;

use crate::support::cs::csharp;

#[test]
fn should_generate_the_core_definition_for_the_cs_core() {
    let major = load_major(Path::new(env!("DUPLEX")).join("core"), 1);

    let module = Module::generate_types(major, "Duplex");

    csharp().assert_up_to_date("src/Definition.g.cs", &module);
}

#[test]
fn should_generate_the_calculator_for_the_cs_tests() {
    let major = load_major(resolve_definition_path("calculator"), 1);

    let module = Module::generate_protocol(major, "Duplex.Tests.Calculator");

    csharp().assert_up_to_date("tests/Generated/Calculator.g.cs", &module);
}

#[test]
fn should_generate_the_layouts_for_the_cs_tests() {
    let major = load_major(resolve_definition_path("layouts"), 1);

    let module = Module::generate_types(major, "Duplex.Tests.Layouts");

    csharp().assert_up_to_date("tests/Generated/Layouts.g.cs", &module);
}

#[test]
fn should_generate_the_sensor_for_the_cs_tests() {
    let major = load_major(resolve_definition_path("tags"), 1);

    let module = Module::generate_protocol(major, "Duplex.Tests.Sensor");

    csharp().assert_up_to_date("tests/Generated/Sensor.g.cs", &module);
}
