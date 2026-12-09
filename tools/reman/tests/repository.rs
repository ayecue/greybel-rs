use reman::language::Scope;
use reman::repository::Repository;

use crate::support::Fixture;
use crate::support::repository::format_edges;

#[test]
fn should_inherit_project_defaults_from_the_workspace_file() {
    let fixture = Fixture::new();

    fixture
        .write_cargo_workspace("rs")
        .write_file(
            "rs/reman.toml",
            "[workspace]\nlanguage = \"rust\"\n\n[workspace.project]\nchangelog = \"CHANGES.md\"\n",
        )
        .write_crate("rs", "core", &[], Some("library"));

    let repository = fixture.repository();

    assert_eq!(
        repository.nodes[repository.resolve("core").unwrap()].changelog(),
        std::path::Path::new("rs/core/CHANGES.md")
    );
}

#[test]
fn should_leave_a_package_without_a_file_out_of_the_projects() {
    let fixture = Fixture::new();

    fixture
        .write_cargo_workspace("rs")
        .write_crate("rs", "core", &[], Some("library"))
        .write_crate("rs", "test-support", &[], None);

    let repository = fixture.repository();

    assert_eq!(
        repository
            .projects()
            .map(|(_, node)| node.id.as_str())
            .collect::<Vec<_>>(),
        ["rs/core"]
    );
}

#[test]
fn should_link_a_cargo_path_dependency() {
    let fixture = Fixture::new();

    fixture
        .write_cargo_workspace("rs")
        .write_crate("rs", "core", &[], Some("library"))
        .write_crate("rs", "app", &["core"], Some("app"));

    let repository = fixture.repository();

    assert_eq!(
        format_edges(&repository, Scope::Normal),
        ["rs/app -> rs/core"]
    );
}

#[test]
fn should_link_a_dev_dependency_for_tests_only() {
    let fixture = Fixture::new();

    fixture
        .write_cargo_workspace("rs")
        .write_crate("rs", "test-support", &[], None)
        .write_file(
            "rs/core/Cargo.toml",
            "[package]\nname = \"core\"\nversion = \"0.1.0\"\n\n[dev-dependencies]\ntest-support = { path = \"../test-support\" }\n",
        )
        .write_file("rs/core/src/lib.rs", "");

    let repository = fixture.repository();

    assert_eq!(
        format_edges(&repository, Scope::Dev),
        ["rs/core -> rs/test-support"]
    );
}

#[test]
fn should_link_a_definition_macro_path_to_its_definition() {
    let fixture = Fixture::new();

    fixture
        .write_file(
            ".cargo/config.toml",
            "[env]\nPROTOCOLS = { value = \"protocols\", relative = true, force = true }\n",
        )
        .write_file(
            "protocols/reman.toml",
            "[workspace]\nlanguage = \"duplex\"\n",
        )
        .write_file("protocols/io/model.protocol", "use core 1.0;\n")
        .write_file("protocols/io/.history/1.notes", "# 1.0\n\nno changes\n")
        .write_cargo_workspace("rs")
        .write_crate("rs", "io", &[], Some("library"))
        .write_file(
            "rs/io/src/lib.rs",
            "duplex::include_types!(\"$PROTOCOLS/io\", major = 1);\n",
        );

    let repository = fixture.repository();

    assert_eq!(
        format_edges(&repository, Scope::Normal),
        ["rs/io -> duplex/io"]
    );
}

#[test]
fn should_link_an_env_path_joined_by_concat_to_the_package_it_names() {
    let fixture = Fixture::new();

    fixture
        .write_file(
            ".cargo/config.toml",
            "[env]\nTOOLS = { value = \"rs\", relative = true, force = true }\nTARGET = { value = \"target\", relative = true }\n",
        )
        .write_cargo_workspace("rs")
        .write_crate("rs", "tool", &[], Some("app"))
        .write_crate("rs", "core", &[], Some("library"))
        .write_file(
            "rs/core/src/lib.rs",
            "const TOOL: &str = concat!(env!(\"TOOLS\"), \"/tool/src\");\nconst OUT: &str = env!(\"TARGET\");\n",
        );

    let repository = fixture.repository();

    assert_eq!(
        format_edges(&repository, Scope::Normal),
        ["rs/core -> rs/tool"]
    );
    assert!(
        repository.inputs.is_empty(),
        "build output is no input: {:?}",
        repository.inputs
    );
}

#[test]
fn should_link_a_pnpm_link_override_across_workspaces() {
    let fixture = Fixture::new();

    fixture
        .write_file("common/pnpm-workspace.yaml", "packages:\n  - '*'\n")
        .write_file("common/reman.toml", "[workspace]\nlanguage = \"typescript\"\n")
        .write_file("common/emitter/package.json", "{ \"name\": \"emitter\", \"version\": \"0.1.0\" }\n")
        .write_file("apps/pnpm-workspace.yaml", "packages:\n  - '*'\noverrides:\n  emitter: link:../common/emitter\n")
        .write_file("apps/reman.toml", "[workspace]\nlanguage = \"typescript\"\n")
        .write_file("apps/site/package.json", "{ \"name\": \"site\", \"version\": \"0.1.0\", \"dependencies\": { \"emitter\": \"^0.1.0\" } }\n");

    let repository = fixture.repository();

    assert_eq!(
        format_edges(&repository, Scope::Normal),
        ["ts/site -> ts/emitter"]
    );
}

#[test]
fn should_link_a_dotnet_project_through_a_folder_property() {
    let fixture = Fixture::new();

    fixture
        .write_file(
            "dotnet/Directory.Build.props",
            "<Project><PropertyGroup><Libraries>$([System.IO.Path]::GetFullPath('$(MSBuildThisFileDirectory)'))</Libraries></PropertyGroup></Project>\n",
        )
        .write_file("dotnet/reman.toml", "[workspace]\nlanguage = \"dotnet\"\n")
        .write_file("dotnet/core/src/Core.csproj", "<Project><PropertyGroup><Version>1.0.0</Version></PropertyGroup></Project>\n")
        .write_file(
            "dotnet/plugin/src/Plugin.csproj",
            "<Project><ItemGroup><Compile Include=\"$(Libraries)core/src/**/*.cs\" /></ItemGroup></Project>\n",
        );

    let repository = fixture.repository();

    assert_eq!(
        format_edges(&repository, Scope::Normal),
        ["dotnet/Plugin -> dotnet/Core"]
    );
}

#[test]
fn should_reject_an_unknown_key() {
    let fixture = Fixture::new();

    fixture.write_cargo_workspace("rs").write_file(
        "rs/reman.toml",
        "[workspace]\nlanguage = \"rust\"\nlanguages = 1\n",
    );

    let load_result = Repository::load(fixture.root());

    assert!(load_result.is_err());
}

#[test]
fn should_give_the_schemas_of_a_workspace_its_prefix() {
    let fixture = Fixture::new();

    fixture
        .write_file(
            "protocols/reman.toml",
            "[workspace]\nlanguage = \"duplex\"\n",
        )
        .write_file(
            "schemas/reman.toml",
            "[workspace]\nlanguage = \"duplex\"\nprefix = \"schema\"\n",
        );

    for folder in ["protocols/io", "protocols/language-server"] {
        fixture
            .write_file(&format!("{folder}/model.protocol"), "use core 1.0;\n")
            .write_file(&format!("{folder}/.history/1.notes"), "# 1.0\n");
    }

    fixture
        .write_file("schemas/language-server/model.schema", "use typedef 1.0;\n")
        .write_file(
            "schemas/language-server/.history/1.notes",
            "# 1.0\n\nno changes\n\n# 1.1 (open)\n",
        );

    let repository = fixture.repository();

    assert_eq!(
        repository
            .nodes
            .iter()
            .map(|node| format!(
                "{} {}",
                node.id,
                node.package.version.as_deref().unwrap_or_default()
            ))
            .collect::<Vec<_>>(),
        [
            "duplex/io 1.0",
            "duplex/language-server 1.0",
            "schema/language-server 1.1"
        ]
    );
}
