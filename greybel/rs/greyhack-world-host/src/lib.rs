//! World servers: [`WorldHost`] (feature `host`) is one world with its connections, platform-neutral, and
//! [`LoopbackWorldServer`] (feature `program`) serves it to runtimes over loopback TCP; feature `protocol` alone has
//! the world-host protocol. Each connection carries the `greyhack-world` protocol for programs and the
//! `greyhack-world-host` protocol, which describes and resets the world.

#[cfg(feature = "program")]
mod loopback_server;
#[cfg(feature = "program")]
mod options;
pub mod protocol;
#[cfg(feature = "program")]
mod store;
#[cfg(feature = "host")]
mod world_host;
#[cfg(feature = "program")]
mod world_server_program;

#[cfg(feature = "program")]
pub use loopback_server::{LoopbackWorldServer, ServeError};
#[cfg(feature = "program")]
pub use options::ServeOptions;
#[cfg(feature = "host")]
pub use world_host::{WorldGeneration, WorldHost, WorldSource};
#[cfg(feature = "program")]
pub use world_server_program::WorldServerProgram;
