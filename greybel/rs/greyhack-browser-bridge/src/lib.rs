//! The Grey Hack browser plugin's native side: the bridge the plugin calls through [`exports`], and the sandboxed
//! renderer process it starts, which renders pages with Ultralight. They communicate over the `greyhack-browser`
//! protocol on the renderer's standard streams.

pub mod bridge;
pub mod exports;
pub mod protocol;
pub mod renderer;
mod renderer_program;

pub use renderer::{Asset, AssetFolder};
pub use renderer_program::RendererProgram;
