//! The settings greybel-vs mirrors from `greybel.json`: what `schemas/greybel` decides of their declarations in
//! `package.json`.

use crate::support::package_json::PackageJson;
use crate::support::vscode_settings::VsCodeSettingTable;
use crate::support::{assert_up_to_date, greybel_vs};

#[test]
fn should_declare_the_settings_that_mirror_greybel_json_as_the_schema_does() {
    let path = greybel_vs().join("package.json");
    let mut package =
        PackageJson::parse(&std::fs::read_to_string(&path).expect("package.json is read"));

    package.apply(&VsCodeSettingTable::load());

    assert_up_to_date(&path, &package.to_text());
}
