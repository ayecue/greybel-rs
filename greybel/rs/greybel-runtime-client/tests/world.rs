use crate::support::create_world_service;

#[test]
fn should_use_a_distinct_service_key_for_each_seed_and_worlds_folder() {
    let keys = [
        create_world_service(None)
            .create_service_use("a@/tmp/w")
            .key,
        create_world_service(Some("/tmp/w"))
            .create_service_use("a")
            .key,
        create_world_service(None).create_service_use("a").key,
    ];

    assert_eq!(
        keys,
        [
            r#"world:["a@/tmp/w"]"#,
            r#"world:["a","/tmp/w"]"#,
            r#"world:["a"]"#
        ]
    );
}
