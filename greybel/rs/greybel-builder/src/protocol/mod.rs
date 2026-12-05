mod failure;
#[cfg(feature = "program")]
mod location;
mod progress;
#[cfg(feature = "program")]
mod transpile;

duplex_core::include_protocol!("$PROTOCOLS/builder", major = 2, role = provider);
