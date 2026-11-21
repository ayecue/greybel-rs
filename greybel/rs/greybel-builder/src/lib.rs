//! Provides (feature `program`; `protocol` alone has the builder protocol and [`SourceMapIndex`]) GreyScript project builds, file imports, and source transformations ([`build()`], [`import()`],
//! [`transform()`]) with pluggable document providers. [`Builder`] serves these operations over duplex and obtains
//! editor files through the documents protocol.

#[cfg(feature = "program")]
mod build;
#[cfg(feature = "program")]
mod builder;
#[cfg(all(feature = "program", not(target_family = "wasm")))]
mod builder_program;
#[cfg(feature = "program")]
mod deploy;
#[cfg(feature = "program")]
mod import;
pub mod protocol;
mod source_map_index;

#[cfg(feature = "program")]
pub use build::BuildRun;
#[cfg(feature = "program")]
pub use builder::Builder;
#[cfg(all(feature = "program", not(target_family = "wasm")))]
pub use builder_program::BuilderProgram;
#[cfg(feature = "program")]
pub use deploy::{DeployObserver, GameProbe};
#[cfg(feature = "program")]
pub use import::ImportRun;
pub use source_map_index::SourceMapIndex;
