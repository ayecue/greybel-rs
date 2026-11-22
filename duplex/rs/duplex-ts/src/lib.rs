//! Generates TypeScript [`Module`]s for one duplex definition major version for the `duplex-core` TypeScript package.

#![warn(missing_docs)]
mod declaration;
mod module;

pub use duplex_protocol::Role;
pub use module::Module;
