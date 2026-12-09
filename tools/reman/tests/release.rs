use reman::release::changelog::Changelog;
use reman::release::{PublishOptions, Publisher};

use crate::support::Fixture;
use crate::support::release::{
    LOCK_FILE, apply, create_definitions, create_diamond, create_plan, create_schemas,
    format_versions, prepare,
};

#[test]
fn should_bump_a_dependent_once_for_two_changed_dependencies() {
    let fixture = create_diamond();

    fixture
        .write_change_file("left", &[("left", "minor")], "Left.")
        .write_change_file("right", &[("right", "patch")], "Right.");

    let repository = fixture.repository();
    let plan = create_plan(&repository);

    assert_eq!(
        format_versions(&repository, &plan),
        [
            "rs/left 0.1.0 -> 0.2.0",
            "rs/right 0.1.0 -> 0.1.1",
            "rs/app 0.1.0 -> 0.1.1"
        ]
    );
}

#[test]
fn should_bump_by_the_furthest_level_of_its_change_files() {
    let fixture = create_diamond();

    fixture
        .write_change_file("one", &[("app", "patch")], "One.")
        .write_change_file("two", &[("app", "major")], "Two.");

    let repository = fixture.repository();
    let plan = create_plan(&repository);

    assert_eq!(
        format_versions(&repository, &plan),
        ["rs/app 0.1.0 -> 1.0.0"]
    );
}

#[test]
fn should_bump_a_project_named_twice_in_one_change_file_by_its_furthest_level() {
    let fixture = create_diamond();

    fixture.write_change_file("twice", &[("rs/app", "major"), ("app", "patch")], "Twice.");

    let repository = fixture.repository();
    let plan = create_plan(&repository);

    assert_eq!(
        format_versions(&repository, &plan),
        ["rs/app 0.1.0 -> 1.0.0"]
    );
    apply(&repository);
    assert_eq!(
        fixture.read("rs/app/CHANGELOG.md"),
        "# app\n\n## 1.0.0 · 2026-02-02\n\n### Major changes\n\n- Twice.\n"
    );
}

#[test]
fn should_not_release_a_project_named_none() {
    let fixture = create_diamond();

    fixture.write_change_file("comments", &[("core", "none")], "");

    let repository = fixture.repository();
    let plan = create_plan(&repository);

    assert!(plan.releases.is_empty());
}

#[test]
fn should_prefix_a_dependency_note_with_the_project_it_was_made_in() {
    let fixture = create_diamond();

    fixture.write_change_file("core", &[("core", "minor")], "Faster lookups.");
    apply(&fixture.repository());

    let changelog = fixture.read("rs/app/CHANGELOG.md");

    assert_eq!(
        changelog,
        "# app\n\n## 0.1.1 · 2026-02-02\n\n### Patch changes\n\n- core: Faster lookups.\n"
    );
}

#[test]
fn should_write_a_change_reaching_a_project_twice_once() {
    let fixture = create_diamond();

    fixture.write_change_file(
        "both",
        &[("left", "patch"), ("right", "patch")],
        "Both sides.",
    );
    apply(&fixture.repository());

    let changelog = fixture.read("rs/app/CHANGELOG.md");

    assert_eq!(
        changelog,
        "# app\n\n## 0.1.1 · 2026-02-02\n\n### Patch changes\n\n- left, right: Both sides.\n"
    );
}

#[test]
fn should_write_an_inherited_cargo_version_as_the_crate_s_own() {
    let fixture = create_diamond();

    fixture.write_change_file("core", &[("core", "minor")], "Core.");
    apply(&fixture.repository());

    let manifest = fixture.read("rs/core/Cargo.toml");

    assert!(manifest.contains("\nversion = \"0.2.0\"\n"), "{manifest}");
}

#[test]
fn should_write_a_new_version_into_the_lock_file() {
    let fixture = create_diamond();

    fixture.write_file(
        "rs/Cargo.lock",
        "version = 4\n\n[[package]]\nname = \"core\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"left\"\nversion = \"0.1.0\"\ndependencies = [\n \"core\",\n]\n",
    );
    fixture
        .commit()
        .write_change_file("core", &[("core", "minor")], "Core.");
    apply(&fixture.repository());

    let lock = fixture.read("rs/Cargo.lock");

    assert!(
        lock.contains("name = \"core\"\nversion = \"0.2.0\""),
        "{lock}"
    );
}

#[test]
fn should_move_the_change_files_into_the_folder_of_the_release() {
    let fixture = create_diamond();

    fixture.write_change_file("core", &[("core", "patch")], "Core.");
    apply(&fixture.repository());

    let change_file_state = (
        fixture.exists(".changes/pending/core.md"),
        fixture.read(".changes/2026-02-02/core.md"),
    );

    assert_eq!(
        change_file_state,
        (false, "---\ncore: patch\n---\n\nCore.\n".to_owned())
    );
}

#[test]
fn should_number_the_folder_of_a_second_release_on_one_day() {
    let fixture = create_diamond();

    fixture.write_change_file("core", &[("core", "patch")], "Core.");
    apply(&fixture.repository());
    fixture.write_change_file("left", &[("left", "patch")], "Left.");
    apply(&fixture.repository());

    let exists = fixture.exists(".changes/2026-02-02-2/left.md");

    assert!(exists);
}

#[test]
fn should_record_the_released_versions() {
    let fixture = create_diamond();

    fixture.write_change_file("core", &[("core", "patch")], "Core.");
    apply(&fixture.repository());

    let record = fixture.read(".changes/release.toml");

    assert!(
        record.contains("\"rs/core\" = \"0.1.1\"") && record.contains("\"rs/left\" = \"0.1.1\""),
        "{record}"
    );
}

#[test]
fn should_replace_only_the_top_level_package_json_version() {
    let fixture = Fixture::new();

    fixture
        .write_file("ts/pnpm-workspace.yaml", "packages:\n  - '*'\n")
        .write_file("ts/reman.toml", "[workspace]\nlanguage = \"typescript\"\n")
        .write_file("ts/site/package.json", "{\n  \"name\": \"site\",\n  \"version\": \"1.0.0\",\n  \"engines\": { \"version\": \"1.0.0\" }\n}\n")
        .write_file("ts/site/reman.toml", "[project]\nkind = \"site\"\n")
        .write_release_record()
        .commit()
        .write_change_file("site", &[("site", "minor")], "Site.");
    apply(&fixture.repository());

    let manifest = fixture.read("ts/site/package.json");

    assert_eq!(
        manifest,
        "{\n  \"name\": \"site\",\n  \"version\": \"1.1.0\",\n  \"engines\": { \"version\": \"1.0.0\" }\n}\n"
    );
}

#[test]
fn should_insert_a_section_above_the_newest_release() {
    let existing_changelog = "# app\n\nIntro.\n\n## 0.1.0 · 2026-01-01\n\n- First.\n";

    let changelog =
        Changelog::new(existing_changelog).insert_section("## 0.2.0 · 2026-02-02\n\n- Second.\n");

    assert_eq!(
        changelog,
        "# app\n\nIntro.\n\n## 0.2.0 · 2026-02-02\n\n- Second.\n\n## 0.1.0 · 2026-01-01\n\n- First.\n"
    );
}

#[test]
fn should_publish_an_app_without_a_tag() {
    let fixture = create_diamond();
    let repository = fixture.repository();
    let options = PublishOptions {
        dry_run: true,
        draft: true,
        offline: true,
    };

    let publications = Publisher::new(&repository, &options)
        .unwrap()
        .publish(&mut Vec::new())
        .unwrap();

    assert_eq!(
        publications
            .iter()
            .map(|app| app.tag.as_str())
            .collect::<Vec<_>>(),
        ["app/v0.1.0"]
    );
}

#[test]
fn should_list_an_app_tagged_at_head_without_creating_its_release() {
    let fixture = create_diamond();

    fixture.tag("app/v0.1.0");

    let repository = fixture.repository();
    let options = PublishOptions {
        dry_run: true,
        draft: true,
        offline: true,
    };

    let publications = Publisher::new(&repository, &options)
        .unwrap()
        .publish(&mut Vec::new())
        .unwrap();

    assert_eq!(
        publications
            .iter()
            .map(|app| (app.tag.as_str(), app.is_new))
            .collect::<Vec<_>>(),
        [("app/v0.1.0", false)]
    );
}

#[test]
fn should_not_publish_an_app_whose_tag_names_an_earlier_commit() {
    let fixture = create_diamond();

    fixture.tag("app/v0.1.0");
    fixture.write_file("notes.txt", "later\n").commit();

    let repository = fixture.repository();
    let options = PublishOptions {
        dry_run: true,
        draft: true,
        offline: true,
    };

    let publications = Publisher::new(&repository, &options)
        .unwrap()
        .publish(&mut Vec::new())
        .unwrap();

    assert!(publications.is_empty());
}

#[test]
fn should_mark_the_latest_app_in_the_publications() {
    let fixture = create_diamond();

    fixture
        .write_file(
            "rs/app/reman.toml",
            "[project]\nkind = \"app\"\nlatest = true\n",
        )
        .commit();

    let repository = fixture.repository();
    let options = PublishOptions {
        dry_run: true,
        draft: true,
        offline: true,
    };

    let publications = Publisher::new(&repository, &options)
        .unwrap()
        .publish(&mut Vec::new())
        .unwrap();

    assert_eq!(
        publications
            .iter()
            .map(|app| (app.tag.as_str(), app.latest, app.is_new))
            .collect::<Vec<_>>(),
        [("app/v0.1.0", true, true)]
    );
}

#[test]
fn should_publish_an_app_under_its_own_tag() {
    let fixture = create_diamond();

    fixture
        .write_file(
            "rs/app/reman.toml",
            "[project]\nkind = \"app\"\ntag = \"tool/v{version}\"\n",
        )
        .commit();

    let repository = fixture.repository();
    let options = PublishOptions {
        dry_run: true,
        draft: true,
        offline: true,
    };

    let publications = Publisher::new(&repository, &options)
        .unwrap()
        .publish(&mut Vec::new())
        .unwrap();

    assert_eq!(
        publications
            .iter()
            .map(|app| app.tag.as_str())
            .collect::<Vec<_>>(),
        ["tool/v0.1.0"]
    );
}

#[test]
fn should_replace_every_version_element_of_a_dotnet_package_keeping_its_layout() {
    let fixture = Fixture::new();

    fixture
        .write_file("dotnet/Directory.Build.props", "<Project />\n")
        .write_file("dotnet/reman.toml", "[workspace]\nlanguage = \"dotnet\"\n")
        .write_file(
            "dotnet/hook/src/Hook.csproj",
            "<Project>\n  <PropertyGroup>\n    <Version>1.2.6</Version>\n    <AssemblyVersion> 1.2.6 </AssemblyVersion>\n    <Description>1.2.6</Description>\n  </PropertyGroup>\n</Project>\n",
        )
        .write_file("dotnet/hook/reman.toml", "[project]\nkind = \"library\"\n")
        .write_release_record()
        .commit()
        .write_change_file("hook", &[("Hook", "patch")], "Hook.");
    apply(&fixture.repository());

    let project = fixture.read("dotnet/hook/src/Hook.csproj");

    assert_eq!(
        project,
        "<Project>\n  <PropertyGroup>\n    <Version>1.2.7</Version>\n    <AssemblyVersion> 1.2.7 </AssemblyVersion>\n    <Description>1.2.6</Description>\n  </PropertyGroup>\n</Project>\n"
    );
}

#[test]
fn should_read_the_notes_of_a_release_up_to_the_next() {
    let text = "# app\n\n## 0.2.0 · 2026-02-02\n\n- Second.\n\n```text\n## 9.9.9 is not a heading\n```\n\n## 0.1.0 · 2026-01-01\n\n- First.\n";

    let notes = Changelog::new(text).notes_of("0.2.0");

    assert_eq!(
        notes.as_deref(),
        Some("- Second.\n\n```text\n## 9.9.9 is not a heading\n```")
    );
}

#[test]
fn should_lock_the_open_definitions_of_the_plan_after_writing_the_edits() {
    let fixture = create_definitions(LOCK_FILE);
    let repository = fixture.repository();

    prepare(&repository).unwrap().save(false).unwrap();

    assert_eq!(fixture.read("locked.txt"), "protocols/io\n");
    assert!(fixture.read("protocols/io/CHANGELOG.md").contains("## 1.1"));
}

#[test]
fn should_print_the_lock_command_of_a_dry_run_without_running_it() {
    let fixture = create_definitions(LOCK_FILE);
    let preparation = prepare(&fixture.repository()).unwrap();

    assert_eq!(
        preparation
            .locks
            .iter()
            .map(|lock| lock.command.as_str())
            .collect::<Vec<_>>(),
        ["printf '%s\n' protocols/io > locked.txt"]
    );
    preparation.save(true).unwrap();
    assert!(!fixture.exists("locked.txt"));
}

#[test]
fn should_run_no_lock_command_for_a_plan_without_definitions() {
    let fixture = create_diamond();

    fixture
        .write_file(
            "reman.toml",
            &format!("{}{LOCK_FILE}", crate::support::ROOT_FILE),
        )
        .write_change_file("core", &[("core", "minor")], "Core.");

    let preparation = prepare(&fixture.repository()).unwrap();

    assert!(preparation.locks.is_empty());
    preparation.save(false).unwrap();
    assert!(!fixture.exists("locked.txt"));
}

#[test]
fn should_name_a_failed_lock_command_and_its_output() {
    let fixture = create_definitions(
        "[languages.duplex]\nlock = \"echo cannot lock {folders} >&2; exit 3\"\n",
    );
    let error = prepare(&fixture.repository())
        .unwrap()
        .save(false)
        .unwrap_err()
        .to_string();

    assert!(
        error.starts_with("`echo cannot lock protocols/io >&2; exit 3` failed"),
        "{error}"
    );
    assert!(error.ends_with("cannot lock protocols/io\n"), "{error}");
}

#[test]
fn should_refuse_to_release_an_open_definition_without_a_lock_command() {
    let fixture = create_definitions("");
    let error = prepare(&fixture.repository()).err().unwrap().to_string();

    assert_eq!(
        error,
        "duplex/io 1.1 is open; set `lock` in [languages.duplex] to lock it on release"
    );
}

#[test]
fn should_refuse_a_lock_command_of_a_language_versioned_by_its_manifest() {
    let fixture = Fixture::new();

    fixture.write_file(
        "reman.toml",
        &format!(
            "{}[languages.rust]\nlock = \"true {{folders}}\"\n",
            crate::support::ROOT_FILE
        ),
    );

    let error = reman::repository::Repository::load(fixture.root())
        .err()
        .unwrap()
        .to_string();

    assert_eq!(
        error,
        "[languages.rust]: `lock` needs a language versioned by its history, such as duplex"
    );
}

#[test]
fn should_lock_a_planned_schema_after_the_schemas_it_imports() {
    let fixture = create_schemas();
    let repository = fixture.repository();
    let preparation = prepare(&repository).unwrap();

    assert_eq!(
        format_versions(&repository, &preparation.plan),
        ["schema/alpha 1.0 -> 1.0", "schema/zeta 1.0 -> 1.0"]
    );
    preparation.save(false).unwrap();
    assert_eq!(fixture.read("locked.txt"), "schemas/zeta\nschemas/alpha\n");
}
