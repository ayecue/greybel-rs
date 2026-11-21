//! Executes and debugs GreyScript programs (feature `program`; `protocol` alone has only the runtime protocol). [`Runtime`] runs one launch at a time with [`Host`] resources and
//! [`Controller`] commands. [`EditorHost`] connects editors through duplex runtime, io, and documents protocols.

#[cfg(feature = "program")]
mod breakpoints;
#[cfg(feature = "program")]
mod editor;
#[cfg(feature = "program")]
mod program;
pub mod protocol;
#[cfg(feature = "program")]
mod runtime;
#[cfg(all(feature = "program", not(target_family = "wasm")))]
mod runtime_program;
#[cfg(feature = "program")]
mod uri;
#[cfg(feature = "program")]
mod world;

#[cfg(feature = "program")]
pub use editor::EditorHost;
#[cfg(feature = "program")]
pub use program::PLAYER_USER;
#[cfg(feature = "program")]
pub use runtime::{Controller, Host, Runtime, Yielder};
#[cfg(all(feature = "program", not(target_family = "wasm")))]
pub use runtime_program::{RuntimeProgram, RuntimeServices};
#[cfg(not(target_family = "wasm"))]
#[cfg(feature = "program")]
pub use world::tcp::connect_over_tcp;
#[cfg(feature = "program")]
pub use world::{LaunchWorld, WorldFactory, WorldFuture};
