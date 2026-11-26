//! The declarations of `typedef/fixtures/limits` with both codecs, and of `typedef/fixtures/screen` and
//! `typedef/fixtures/panel`, which import it.

pub mod limits {
    typecast_macros::include_schema!(
        "$TYPEDEF/fixtures/limits",
        major = 1,
        codecs = [binary, json]
    );
}

pub mod screen {
    typecast_macros::include_schema!(
        "$TYPEDEF/fixtures/screen",
        major = 1,
        codecs = [binary, json],
        imports = { limits = super::limits }
    );
}

pub mod panel {
    typecast_macros::include_schema!(
        "$TYPEDEF/fixtures/panel",
        major = 1,
        codecs = [json],
        imports = { limits = super::limits }
    );
}
