use reman::git::Git;

use super::Fixture;

pub fn create_history() -> (Fixture, String) {
    let fixture = Fixture::new();

    fixture
        .write_file("kept.txt", "kept\n")
        .write_file("changed.txt", "first\n")
        .commit();

    let base = Git::open(fixture.root()).unwrap().head().unwrap();

    fixture.write_file("changed.txt", "second\n").commit();

    (fixture, base)
}
