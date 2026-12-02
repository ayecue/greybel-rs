use crate::support::Project;

#[test]
fn should_list_and_delete_worlds_through_the_daemon() {
    let project = Project::new(&[]);
    let worlds = project.path("worlds");
    let empty = project.run_in_machine_world(&["world", "list", "--json"], &worlds);

    assert!(empty.success(), "{empty:?}");
    assert_eq!(empty.stdout().trim(), "[]");

    let locate_result =
        project.run_in_machine_world(&["world", "locate", "--seed", "alpha"], &worlds);

    assert!(locate_result.success(), "{locate_result:?}");

    let list_result = project.run_in_machine_world(&["world", "list", "--json"], &worlds);

    assert!(list_result.success(), "{list_result:?}");

    let entries: serde_json::Value =
        serde_json::from_str(list_result.stdout().trim()).expect("the world list is JSON");

    assert_eq!(entries.as_array().expect("an array").len(), 1);
    assert_eq!(entries[0]["seed"], "alpha");
    assert!(
        entries[0]["file"]
            .as_str()
            .expect("a file")
            .ends_with(".db")
    );
    assert!(
        entries[0]["size"]
            .as_str()
            .expect("a size")
            .parse::<u64>()
            .expect("a numeric size")
            > 0
    );

    let delete_failure =
        project.run_in_machine_world(&["world", "delete", "--seed", "alpha"], &worlds);

    assert!(!delete_failure.success(), "{delete_failure:?}");
    assert!(
        delete_failure.stderr().contains("--stop"),
        "{delete_failure:?}"
    );

    let table = project.run_in_machine_world(&["world", "list"], &worlds);

    assert!(table.success(), "{table:?}");
    assert!(table.stdout().contains("alpha"), "{table:?}");
    assert!(table.stdout().contains("yes"), "{table:?}");

    let delete_result =
        project.run_in_machine_world(&["world", "delete", "--seed", "alpha", "--stop"], &worlds);

    assert!(delete_result.success(), "{delete_result:?}");

    let empty = project.run_in_machine_world(&["world", "list", "--json"], &worlds);

    assert!(empty.success(), "{empty:?}");
    assert_eq!(empty.stdout().trim(), "[]");
}
