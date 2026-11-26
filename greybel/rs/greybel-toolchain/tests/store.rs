use std::time::Duration;

use greybel_toolchain::ToolchainError;

use crate::support::feed::{FeedRelease, FeedServer};
use crate::support::index::ToolchainIndexFile;

#[test]
fn should_install_versions_side_by_side_and_list_them_newest_first() {
    let feed = FeedServer::start(&[FeedRelease::OLD, FeedRelease::NEW]);
    let store = feed.create_store("side-by-side");

    store.install("0.3.0").expect("installs 0.3.0");
    store.install("0.4.1").expect("installs 0.4.1");

    let versions: Vec<String> = store
        .list()
        .into_iter()
        .map(|toolchain| toolchain.version)
        .collect();
    let programs = [
        std::fs::read_to_string(FeedServer::resolve_program_path(&store, "0.3.0"))
            .expect("reads 0.3.0"),
        std::fs::read_to_string(FeedServer::resolve_program_path(&store, "0.4.1"))
            .expect("reads 0.4.1"),
    ];

    assert_eq!(
        (versions, programs),
        (
            vec!["0.4.1".to_owned(), "0.3.0".to_owned()],
            ["greybel 0.3.0".to_owned(), "greybel 0.4.1".to_owned()]
        )
    );
}

#[test]
fn should_use_an_installed_version_that_meets_the_requirement_instead_of_installing() {
    let feed = FeedServer::start(&[FeedRelease::OLD, FeedRelease::NEW]);
    let store = feed.create_store("requirement");

    store.install("0.4.1").expect("installs 0.4.1");

    let compatible = store
        .find_or_install("0.4.0", Some("^0.4"))
        .expect("finds a version");
    let installed_toolchain = store
        .find_or_install("0.3.0", Some("^0.3"))
        .expect("installs 0.3.0");

    assert_eq!(
        (
            compatible.version.as_str(),
            installed_toolchain.version.as_str()
        ),
        ("0.4.1", "0.3.0")
    );
}

#[test]
fn should_refuse_an_archive_whose_checksum_differs() {
    let feed = FeedServer::start(&[FeedRelease {
        sha256: Some("0000000000000000000000000000000000000000000000000000000000000000"),
        ..FeedRelease::NEW
    }]);
    let store = feed.create_store("checksum");
    let failure = store.install("0.4.1");

    assert!(
        matches!(failure, Err(ToolchainError::Download(_))),
        "{failure:?}"
    );
    assert!(store.list().is_empty());
}

#[test]
fn should_install_the_latest_release_of_a_feed_without_release_descriptions() {
    let feed = FeedServer::start(&[FeedRelease {
        has_manifest: false,
        ..FeedRelease::NEW
    }]);
    let store = feed.create_store("latest");
    let toolchain = store.install("0.4.1").expect("installs 0.4.1");
    let absent = feed.create_store("absent").install("0.3.0");

    assert_eq!(toolchain.version, "0.4.1");
    assert!(
        matches!(absent, Err(ToolchainError::Download(_))),
        "{absent:?}"
    );
}

#[test]
fn should_prune_idle_versions_except_the_newest_and_the_exceptions() {
    let feed = FeedServer::start(&[
        FeedRelease::OLD,
        FeedRelease {
            version: "0.3.5",
            program: "greybel 0.3.5",
            ..FeedRelease::OLD
        },
        FeedRelease::NEW,
    ]);
    let store = feed.create_store("unused");

    for version in ["0.3.0", "0.3.5", "0.4.1"] {
        store.install(version).expect("installs the version");
    }

    ToolchainIndexFile::from_store(&store).write_hour_old_index(&["0.3.0", "0.3.5", "0.4.1"]);

    let removals = store.prune(Duration::from_secs(60), &["0.3.5".to_owned()]);
    let versions: Vec<String> = store
        .list()
        .into_iter()
        .map(|toolchain| toolchain.version)
        .collect();

    assert_eq!(
        (removals, versions),
        (
            vec!["0.3.0".to_owned()],
            vec!["0.4.1".to_owned(), "0.3.5".to_owned()]
        )
    );
}

#[test]
fn should_remove_no_version_a_program_of_it_runs_from() {
    let feed = FeedServer::start(&[FeedRelease::OLD, FeedRelease::NEW]);
    let store = feed.create_store("unused");

    for version in ["0.3.0", "0.4.1"] {
        store.install(version).expect("installs the version");
    }

    ToolchainIndexFile::from_store(&store).write_hour_old_index(&["0.3.0", "0.4.1"]);

    let lease = store.acquire_lease("0.3.0").expect("leases the version");
    let prune_result = store.prune(Duration::from_secs(60), &[]);
    let removal = store.remove("0.3.0");

    drop(lease);

    assert!(prune_result.is_empty(), "{prune_result:?}");
    assert!(
        matches!(removal, Err(ToolchainError::InUse { .. })),
        "{removal:?}"
    );
    assert_eq!(
        store.prune(Duration::from_secs(60), &[]),
        vec!["0.3.0".to_owned()]
    );
}

#[test]
fn should_refuse_a_version_that_is_not_a_version() {
    let feed = FeedServer::start(&[FeedRelease::NEW]);
    let failure = feed.create_store("invalid").install("../0.4.1");

    assert!(
        matches!(failure, Err(ToolchainError::InvalidVersion { .. })),
        "{failure:?}"
    );
}

#[test]
fn should_install_a_version_once_when_threads_request_it_at_the_same_time() {
    let feed = FeedServer::start(&[FeedRelease::NEW]);
    let store = feed.create_store("concurrent");
    let installs: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..4)
            .map(|_| scope.spawn(|| store.install("0.4.1")))
            .collect();

        threads
            .into_iter()
            .map(|thread| thread.join().expect("the thread ends"))
            .collect()
    });
    let downloads = std::fs::read_dir(store.folder().join(".downloads"))
        .map(Iterator::count)
        .unwrap_or_default();

    assert!(installs.iter().all(Result::is_ok), "{installs:?}");
    assert_eq!((store.list().len(), downloads), (1, 0));
}

#[test]
fn should_record_the_use_of_a_version_another_program_installed() {
    let feed = FeedServer::start(&[FeedRelease::OLD, FeedRelease::NEW]);
    let store = feed.create_store("adopted");
    let program = store
        .folder()
        .join("0.3.0")
        .join(greybel_toolchain::ReleaseArchive::PROGRAM);

    store.install("0.4.1").expect("installs the newest version");
    std::fs::create_dir_all(program.parent().expect("the version's folder"))
        .expect("creates the folder");
    std::fs::write(&program, "greybel 0.3.0").expect("writes the program");

    let before = std::fs::metadata(program.parent().expect("the version's folder"))
        .and_then(|metadata| metadata.modified())
        .expect("the folder's date");

    std::thread::sleep(Duration::from_millis(1100));
    store.record_use("0.3.0").expect("records the use");

    let removals = store.prune(Duration::from_millis(500), &[]);
    let last_use = store
        .list()
        .into_iter()
        .find(|toolchain| toolchain.version == "0.3.0")
        .map(|toolchain| toolchain.last_use);
    let folder_date = before
        .duration_since(std::time::UNIX_EPOCH)
        .expect("after the epoch")
        .as_secs();

    assert!(removals.is_empty(), "{removals:?}");
    assert!(
        last_use.is_some_and(|last_use| last_use > folder_date),
        "{last_use:?}"
    );
}
