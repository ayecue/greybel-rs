pub mod v1 {
    typedef_macros::include_schema!("$TYPEDEF/fixtures/migration", major = 1);
}

pub mod v2 {
    typedef_macros::include_schema!("$TYPEDEF/fixtures/migration", major = 2);
}
