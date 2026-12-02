//! Renders HTML for the Grey Hack browser plugin with Ultralight, which it loads at run time from the plugin folder.
//! The plugin calls the C functions of [`exports`]; a render thread owns every Ultralight object.

mod assets;
pub mod exports;
pub mod security;
pub mod service;
mod ultralight;

pub use assets::{Asset, AssetFolder};
