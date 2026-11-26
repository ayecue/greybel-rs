pub mod server {
    duplex_core::include_protocol!("$PROTOCOLS/daemon", major = 1, role = provider);
}

pub mod client {
    duplex_core::include_protocol!("$PROTOCOLS/daemon", major = 1, role = client);
}

pub mod host {
    duplex_core::include_protocol!("$PROTOCOLS/daemon-host", major = 1, role = provider);
}

pub mod admin {
    duplex_core::include_protocol!("$PROTOCOLS/daemon-host", major = 1, role = client);
}

pub mod supervisor {
    duplex_core::include_protocol!("$PROTOCOLS/task", major = 1, role = provider);
}

pub mod program {
    duplex_core::include_protocol!("$PROTOCOLS/task", major = 1, role = client);
}
