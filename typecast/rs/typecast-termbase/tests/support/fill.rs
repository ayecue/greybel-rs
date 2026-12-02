typecast_macros::include_schema!("$TYPEDEF/fixtures/fill", major = 1, codecs = [termbase]);

pub fn create_task() -> Task {
    Task {
        client: "root".to_owned(),
        level: Level::High,
        owner: "guest".to_owned(),
        priority: 9,
        retries: 2,
    }
}
