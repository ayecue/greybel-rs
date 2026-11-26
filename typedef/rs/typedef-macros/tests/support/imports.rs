//! The declarations of `typedef/fixtures/limits`, and of `typedef/fixtures/screen`, which imports it.

pub mod limits {
    typedef_macros::include_schema!("$TYPEDEF/fixtures/limits", major = 1);
}

pub mod screen {
    typedef_macros::include_schema!(
        "$TYPEDEF/fixtures/screen",
        major = 1,
        imports = { limits = super::limits }
    );
}

pub mod panel {
    typedef_macros::include_schema!(
        "$TYPEDEF/fixtures/panel",
        major = 1,
        imports = { limits = super::limits }
    );
}
