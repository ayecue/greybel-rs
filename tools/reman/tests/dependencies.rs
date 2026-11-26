use std::collections::BTreeMap;
use std::path::PathBuf;

use reman::dependencies::DependencyVersionTable;

use crate::support::Fixture;
use crate::support::dependencies::{lock_of, two_workspaces};

#[test]
fn should_report_a_package_two_lock_files_resolve_to_compatible_versions() {
    // Arrange
    let fixture = two_workspaces(
        &lock_of(&[("serde", "1.0.1", &[]), ("rand", "0.8.5", &[])]),
        &lock_of(&[("serde", "1.0.2", &[]), ("rand", "0.9.0", &[])]),
    );

    // Act
    let versions = DependencyVersionTable::read(&fixture.repository()).unwrap();

    // Assert
    let drifts: Vec<String> = versions
        .drifts()
        .iter()
        .map(|drift| format!("{} {}", drift.name, drift.describe_versions()))
        .collect();

    assert_eq!(drifts, ["serde 1.0.1 (a/Cargo.lock), 1.0.2 (b/Cargo.lock)"]);
}

#[test]
fn should_move_the_older_version_and_with_depth_its_dependents() {
    // Arrange
    let fixture = two_workspaces(
        &lock_of(&[
            ("serde", "1.0.1", &[]),
            ("serde_json", "1.0.0", &["serde"]),
            ("log", "0.4.1", &[]),
        ]),
        &lock_of(&[("serde", "1.0.2", &[])]),
    );
    let repository = fixture.repository();
    let versions = DependencyVersionTable::read(&repository).unwrap();
    let deeper = BTreeMap::from([(PathBuf::from("a/Cargo.lock"), 1)]);

    // Act
    let updates = versions
        .create_updates(&repository.root, &[], &BTreeMap::new())
        .unwrap();
    let dependents = versions
        .create_updates(&repository.root, &[], &deeper)
        .unwrap();

    // Assert
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].workspace, PathBuf::from("a"));
    assert_eq!(
        updates[0].arguments.join(" "),
        "cargo update --package serde@1.0.1"
    );
    assert_eq!(
        dependents[0].arguments.join(" "),
        "cargo update --package serde@1.0.1 --package serde_json@1.0.0"
    );
}

#[test]
fn should_ignore_path_packages_and_other_registries_versions_of_one_lock_file() {
    // Arrange
    let fixture = Fixture::new();

    fixture
        .cargo_workspace("a")
        .crate_("a", "core", &[], Some("library"))
        .file(
            "a/Cargo.lock",
            &lock_of(&[("serde", "1.0.1", &[]), ("serde", "2.0.0", &[])]),
        )
        .commit();

    // Act
    let versions = DependencyVersionTable::read(&fixture.repository()).unwrap();

    // Assert
    assert!(versions.drifts().is_empty());
}
