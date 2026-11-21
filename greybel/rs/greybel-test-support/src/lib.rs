//! Shared fixtures and harnesses for greybel crates. Crate-specific helpers stay in `tests/support/`; these modules
//! are cross-crate, grouped by what they test and gated by same-named features.

/// Reexports duplex-crate helpers for driving futures and creating temporary folders.
pub use duplex_test_support::{TempFolder, future};

#[cfg(feature = "programs")]
pub mod daemon;
pub mod definition;
#[cfg(any(
    feature = "documents",
    feature = "file-editor",
    feature = "io",
    feature = "lsp",
    feature = "terminal"
))]
pub mod editor;
#[cfg(any(feature = "game", feature = "message-hook"))]
pub mod game;
#[cfg(feature = "greyhack")]
pub mod greyhack;
#[cfg(feature = "interpreter")]
pub mod interpreter;
#[cfg(feature = "world")]
pub mod world;
