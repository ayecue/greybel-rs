pub(super) mod admin {
    duplex_core::include_protocol!("$PROTOCOLS/world-host", major = 1, role = client);
}

pub(super) mod world {
    duplex_core::include_protocol!("$PROTOCOLS/world", major = 1, role = client);
}
