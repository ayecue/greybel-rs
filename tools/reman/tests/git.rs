use std::path::{Path, PathBuf};

use reman::git::Git;

use crate::support::git::create_history;

#[test]
fn should_list_a_file_changed_in_a_commit_since_the_base() {
    let (fixture, base) = create_history();

    let files = Git::open(fixture.root())
        .unwrap()
        .changed_files(&base)
        .unwrap();

    assert_eq!(files, [PathBuf::from("changed.txt")]);
}

#[test]
fn should_list_each_untracked_file_of_a_new_folder() {
    let (fixture, _) = create_history();

    fixture
        .write_file("new/a.txt", "a\n")
        .write_file("new/inner/b.txt", "b\n");

    let git = Git::open(fixture.root()).unwrap();

    let files = git.changed_files(&git.head().unwrap()).unwrap();

    assert_eq!(
        files,
        [PathBuf::from("new/a.txt"), PathBuf::from("new/inner/b.txt")]
    );
}

#[test]
fn should_not_list_a_file_changed_back_to_its_content_at_the_base() {
    let (fixture, base) = create_history();

    fixture.write_file("changed.txt", "first\n");

    let files = Git::open(fixture.root())
        .unwrap()
        .changed_files(&base)
        .unwrap();

    assert!(files.is_empty(), "{files:?}");
}

#[test]
fn should_find_the_last_commit_changing_a_file() {
    let (fixture, base) = create_history();

    fixture.write_file("other.txt", "other\n").commit();

    let commit = Git::open(fixture.root())
        .unwrap()
        .last_commit_of(Path::new("kept.txt"))
        .unwrap();

    assert_eq!(commit, Some(base));
}

#[test]
fn should_read_a_file_at_a_commit() {
    let (fixture, base) = create_history();

    let text = Git::open(fixture.root())
        .unwrap()
        .show(&base, Path::new("changed.txt"))
        .unwrap();

    assert_eq!(text.as_deref(), Some("first\n"));
}

#[test]
fn should_read_paths_relative_to_a_folder_inside_the_working_tree() {
    let (fixture, base) = create_history();

    fixture
        .write_file("sub/inner.txt", "inner\n")
        .commit()
        .write_file("outside.txt", "outside\n");

    let files = Git::open(&fixture.root().join("sub"))
        .unwrap()
        .changed_files(&base)
        .unwrap();

    assert_eq!(files, [PathBuf::from("inner.txt")]);
}
