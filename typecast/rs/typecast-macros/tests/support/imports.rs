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

pub mod ruler {
    typecast_macros::include_schema!(
        "$TYPEDEF/fixtures/ruler",
        major = 1,
        codecs = [binary, json]
    );
}

pub mod gauge {
    typecast_macros::include_schema!(
        "$TYPEDEF/fixtures/gauge",
        major = 1,
        codecs = [binary, json],
        imports = { ruler = super::ruler }
    );
}
