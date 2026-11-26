use greybel_core::Dialect;
use greybel_test_support::interpreter::test_api::{run, run_as, run_with_eager_collection};

use crate::support::create_snapshot;

#[test]
fn should_run_every_script_fixture() {
    insta::glob!("fixtures/greybel/scripts/*.src", |path| {
        let dialect = Dialect::Greybel;
        let (output, error) = run_as(path, dialect);
        let snapshot = create_snapshot(&output, error);
        insta::assert_snapshot!(snapshot);
    });
}

#[test]
fn should_print_the_same_when_collecting_after_every_instruction() {
    insta::glob!("fixtures/greybel/scripts/*.src", |path| {
        if path.ends_with("fib.src") {
            return;
        }
        let expected_output = run(path);
        let collection_output = run_with_eager_collection(path, Dialect::Greybel);
        assert_eq!(collection_output, expected_output, "{}", path.display());
    });
}
