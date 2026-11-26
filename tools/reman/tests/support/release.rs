use reman::release::{Preparation, plan};
use reman::repository::Repository;

use super::Fixture;

pub fn create_diamond() -> Fixture {
    let fixture = Fixture::new();

    fixture
        .write_cargo_workspace("rs")
        .write_crate("rs", "core", &[], Some("library"))
        .write_crate("rs", "left", &["core"], Some("library"))
        .write_crate("rs", "right", &["core"], Some("library"))
        .write_crate("rs", "app", &["left", "right"], Some("app"))
        .write_release_record()
        .commit();

    fixture
}

pub fn create_plan(repository: &Repository) -> plan::Plan {
    Preparation::new(repository, jiff::civil::date(2026, 2, 2))
        .unwrap()
        .plan
}

pub fn format_versions(repository: &Repository, plan: &plan::Plan) -> Vec<String> {
    plan.releases
        .iter()
        .map(|release| {
            format!(
                "{} {} -> {}",
                repository.nodes[release.node].id, release.previous, release.version
            )
        })
        .collect()
}

pub fn apply(repository: &Repository) {
    Preparation::new(repository, jiff::civil::date(2026, 2, 2))
        .unwrap()
        .edits
        .apply()
        .unwrap();
}
