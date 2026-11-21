//! Bindings of the daemon protocol, between clients and the daemon, the daemon-host protocol, which administers the
//! daemon across versions, and the task protocol, between the daemon and the programs it supervises, for both peers of
//! each.

/// The daemon's side of the daemon protocol.
pub mod server {
    duplex_core::include_protocol!("$PROTOCOLS/daemon", major = 1, role = provider);
}

/// A client's side of the daemon protocol.
pub mod client {
    duplex_core::include_protocol!("$PROTOCOLS/daemon", major = 1, role = client);
}

/// The daemon's side of the daemon-host protocol.
pub mod host {
    duplex_core::include_protocol!("$PROTOCOLS/daemon-host", major = 1, role = provider);
}

/// An administrator's side of the daemon-host protocol.
pub mod admin {
    duplex_core::include_protocol!("$PROTOCOLS/daemon-host", major = 1, role = client);
}

/// The daemon's side of the task protocol.
pub mod supervisor {
    duplex_core::include_protocol!("$PROTOCOLS/task", major = 1, role = provider);
}

/// A supervised program's side of the task protocol.
pub mod program {
    duplex_core::include_protocol!("$PROTOCOLS/task", major = 1, role = client);
}
