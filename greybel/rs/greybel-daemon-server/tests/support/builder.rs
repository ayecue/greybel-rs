//! Client-side builder protocol bindings, for relaying a real program's protocol through the daemon.

duplex_core::include_protocol!("$PROTOCOLS/builder", major = 1, role = client);
