use greybel_test_support::definition::protocols::{create_app_typescript, load_major};
use oxc_allocator::Allocator;
use typecast_json_ts::JsonCodec;
use typecast_ts::TsRequirementBuilder;
use typedef_schema::{Literal, RequirementTable, Schema, SchemaLibrary, Value};
use typedef_ts::{Ts, TsDeclarationBuilder, TsImportTable, TsTypeMapper};

use crate::support::package_json::PackageJson;
use crate::support::ts::EXTENSION_SETTINGS_HEADER;
use crate::support::vscode_settings::VsCodeSettingTable;
use crate::support::{assert_up_to_date, resolve_greybel_vs_folder};

#[test]
fn should_declare_the_settings_the_schemas_name_as_the_schemas_do() {
    let path = resolve_greybel_vs_folder().join("package.json");
    let mut package =
        PackageJson::parse(&std::fs::read_to_string(&path).expect("package.json is read"));

    for table in VsCodeSettingTable::load_all() {
        package.apply(&table);
    }

    assert_up_to_date(&path, &package.to_text());
}

#[test]
fn should_generate_the_types_of_the_extension_settings() {
    let schemas = std::path::Path::new(env!("SCHEMAS"));
    let history = SchemaLibrary::new([schemas.to_owned()])
        .load::<Schema>(&schemas.join("greybel-vs"))
        .expect("schemas/greybel-vs loads");
    let version = history.latest().expect("a version");
    let schema = &version.definition;
    let requirements = RequirementTable::new(schema);
    let allocator = Allocator::default();
    let ts = Ts::new(&allocator);
    let arguments = TsRequirementBuilder::new(&ts, &requirements);
    let codec = JsonCodec::new(&ts, schema, &version.additions, &arguments);
    let types = TsTypeMapper::new(&ts);
    let mut statements =
        TsImportTable::new([("greybel", "greybel-project")]).generate_imports(&ts, schema);

    statements.extend(arguments.generate_patterns());
    statements.extend(
        TsDeclarationBuilder::new(&types, schema)
            .with_codec(&codec)
            .generate_declarations(),
    );
    create_app_typescript("greybel-vs", "greybel-vs-assets").assert_up_to_date(
        "src/settings/extension-settings.generated.ts",
        format!("{EXTENSION_SETTINGS_HEADER}{}", ts.print(statements)),
    );
}

#[test]
fn should_default_the_ports_and_the_idle_timeout_to_the_protocol_constants() {
    let settings = VsCodeSettingTable::load("greybel-vs", "ExtensionSettings");
    let constant = |protocol: &str, major: u16, name: &str| {
        let version = load_major(protocol, major);
        let constant = version
            .latest()
            .definition
            .schema()
            .find_constant(name)
            .unwrap_or_else(|| panic!("protocols/{protocol} declares {name}"))
            .clone();

        match constant.value {
            Literal::Number(digits) => Value::Integer(digits.parse().expect("an integer")),
            literal => panic!("{name} is {literal:?}"),
        }
    };
    let hook_port = constant("greyhack", 2, "DEFAULT_PORT");

    assert_eq!(settings.find_default(&["interpreter", "port"]), hook_port);
    assert_eq!(settings.find_default(&["createIngame", "port"]), hook_port);
    assert_eq!(
        settings.find_default(&["daemon", "port"]),
        constant("daemon", 1, "DEFAULT_PORT")
    );
    assert_eq!(
        settings.find_default(&["world", "idleTimeout"]),
        constant("world", 1, "DEFAULT_IDLE_TIMEOUT_SECONDS")
    );
}
