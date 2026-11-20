//! Converts Grey Hack rich text to ANSI ([`ansi_text`]) or plain text ([`plain_text`]), lays it out in a
//! [`TerminalView`], reports its styles and problems ([`TerminalReport`]) and, with the `image` feature, draws it
//! ([`TerminalImage`]). The duplex [`Renderer`] handles terminal ANSI-rendering requests.

#[cfg(feature = "image")]
mod image;
pub mod protocol;
mod renderer;
mod report;
mod text;
mod view;

#[cfg(feature = "image")]
pub use image::TerminalImage;
pub use renderer::Renderer;
pub use report::TerminalReport;
pub use text::{ansi_text, plain_text};
pub use text_mesh_core::{LineLimits, LineSplitRule};
#[cfg(feature = "image")]
pub use text_mesh_raster::RgbaImage;
pub use view::{TerminalView, ViewLine};
