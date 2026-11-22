//! Tokio `duplex-core` drivers for byte streams of records with length headers ([`StreamDriver`]) and spawned-channel ports
//! ([`PortDriver`]).

#![warn(missing_docs)]
mod port;
mod stream;

pub use port::PortDriver;
pub use stream::StreamDriver;
