use crate::support::Project;
use crate::support::release::ReleaseFeedServer;

#[test]
fn should_install_list_and_remove_a_version_through_the_daemon() {
    let project = Project::new(&[]);
    let feed = ReleaseFeedServer::start("99.0.0", "greybel 99", None);
    let run = |arguments: &[&str]| project.run_with_release_feed(arguments, &feed.url);
    let install = run(&["toolchain", "install", "99.0.0"]);
    let list = run(&["toolchain", "list"]);
    let path = run(&["toolchain", "path", "98.0.0", "--requirement", ">=98"]);
    let program = std::fs::read_to_string(path.stdout().trim()).unwrap_or_default();
    let remove = run(&["toolchain", "remove", "99.0.0"]);
    let list_after_remove = run(&["toolchain", "list"]);

    assert!(
        install.success()
            && install
                .stdout()
                .starts_with("greybel 99.0.0 is installed: "),
        "{install:?}"
    );
    assert!(list.stdout().starts_with("99.0.0  "), "{list:?}");
    assert_eq!(program, "greybel 99");
    assert!(remove.success(), "{remove:?}");
    assert!(
        list_after_remove
            .stdout()
            .starts_with("No versions are installed in "),
        "{list_after_remove:?}"
    );
    assert!(!project.toolchain_folder().join("99.0.0").exists());
}

#[test]
fn should_refuse_a_version_the_feed_does_not_have() {
    let project = Project::new(&[]);
    let feed = ReleaseFeedServer::start("99.0.0", "greybel 99", None);
    let install = project.run_with_release_feed(&["toolchain", "install", "98.0.0"], &feed.url);

    assert!(
        !install.success() && install.stderr().contains("98.0.0/release.json"),
        "{install:?}"
    );
}
