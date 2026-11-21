//! Bindings of the protocols a world server speaks: the world-host protocol, which describes and resets it, and the
//! world protocol of the runtimes that connect to it.

/// The world-host protocol's administrator side.
pub(super) mod admin {
    duplex_core::include_protocol!("$PROTOCOLS/world-host", major = 1, role = client);
}

/// The world protocol, whose channel a runtime connects to a world service on.
pub(super) mod world {
    duplex_core::include_protocol!("$PROTOCOLS/world", major = 1, role = client);
}
