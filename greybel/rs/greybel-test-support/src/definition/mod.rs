//! Checks of definitions: metadata, protocols, TextMate grammars and parser nesting.

#[cfg(feature = "meta")]
pub mod meta;
#[cfg(feature = "node-depth")]
pub mod node_depth;
pub mod protocols;
#[cfg(feature = "textmate")]
pub mod textmate;
