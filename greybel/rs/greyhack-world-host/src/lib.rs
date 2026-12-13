#[cfg(feature = "program")]
mod loopback_server;
#[cfg(feature = "program")]
mod options;
pub mod protocol;
#[cfg(feature = "program")]
mod store;
#[cfg(feature = "host")]
mod world_host;
#[cfg(feature = "protocol")]
mod world_list;
#[cfg(feature = "program")]
mod world_server_program;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod world_host_provider;
    #[cfg(feature = "program")]
    pub mod world_index;
    #[cfg(feature = "protocol")]
    pub mod world_list;
}

#[cfg(feature = "program")]
pub use loopback_server::{LoopbackWorldServer, ServeError};
#[cfg(feature = "program")]
pub use options::ServeOptions;
#[cfg(feature = "host")]
pub use world_host::{WorldGeneration, WorldHost, WorldSource};
#[cfg(feature = "protocol")]
pub use world_list::WorldListEntry;
#[cfg(feature = "program")]
pub use world_server_program::WorldServerProgram;
