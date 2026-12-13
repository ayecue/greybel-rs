mod runtime;
mod terminal;
mod world;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod world_client;
    pub mod world_host_client;
}

pub use greyhack_world_host::WorldListEntry;
pub use runtime::{RuntimeClient, RuntimeReport, RuntimeWorld};
pub use terminal::TerminalServer;
pub use world::{
    DEFAULT_IDLE_TIMEOUT, WorldDescription, WorldServerCommand, WorldService, WorldServiceFailure,
    WorldSize,
};
