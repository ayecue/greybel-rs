use crate::support::world_service;

#[test]
fn should_use_a_distinct_service_key_for_each_seed_and_worlds_folder() {
    let keys = [
        world_service(None).service_use("a@/tmp/w").key,
        world_service(Some("/tmp/w")).service_use("a").key,
        world_service(None).service_use("a").key,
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
