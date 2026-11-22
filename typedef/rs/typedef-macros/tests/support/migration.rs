//! The declarations of `typedef/fixtures/migration`, majors 1 and 2.

pub mod v1 {
    typedef_macros::include_schema!("$TYPEDEF/fixtures/migration", major = 1);
}

pub mod v2 {
    typedef_macros::include_schema!("$TYPEDEF/fixtures/migration", major = 2);
}
