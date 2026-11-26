use duplex_cs::Module;
use duplex_test_support::conformance::resolve_definition_path;
use duplex_test_support::generated::load_major;
use typedef_cs::CsNamespaceTable;

use crate::support::cs::{create_csharp_folder, generate_core, generate_units};

#[test]
fn should_generate_the_core_definition_for_the_cs_core() {
    create_csharp_folder().assert_up_to_date("src/Definition.g.cs", generate_core());
}

#[test]
fn should_generate_the_calculator_for_the_cs_tests() {
    let major = load_major(resolve_definition_path("calculator"), 1);

    let module = Module::generate_protocol(major, "Duplex.Tests.Calculator");

    create_csharp_folder().assert_up_to_date("tests/Generated/Calculator.g.cs", &module);
}

#[test]
fn should_generate_the_measure_protocol_and_the_schema_it_imports_for_the_cs_tests() {
    let major = load_major(resolve_definition_path("measure"), 1);
    let imports = CsNamespaceTable::new([("units", "Duplex.Tests.Units")]);
    let module = Module::generate_protocol(major, "Duplex.Tests.Measure").with_imports(&imports);

    create_csharp_folder().assert_up_to_date(
        "tests/Generated/Units.g.cs",
        generate_units("Duplex.Tests.Units"),
    );
    create_csharp_folder().assert_up_to_date("tests/Generated/Measure.g.cs", &module);
}

#[test]
fn should_generate_the_layouts_for_the_cs_tests() {
    let major = load_major(resolve_definition_path("layouts"), 1);

    let module = Module::generate_types(major, "Duplex.Tests.Layouts");

    create_csharp_folder().assert_up_to_date("tests/Generated/Layouts.g.cs", &module);
}

#[test]
fn should_generate_the_sensor_for_the_cs_tests() {
    let major = load_major(resolve_definition_path("tags"), 1);

    let module = Module::generate_protocol(major, "Duplex.Tests.Sensor");

    create_csharp_folder().assert_up_to_date("tests/Generated/Sensor.g.cs", &module);
}
