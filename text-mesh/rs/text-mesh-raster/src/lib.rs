//! Draws text-mesh-webgl meshes without a GPU: each mesh's triangles are rasterized per multisample with the
//! Distance Field or Sprite shader's math, blended like the WebGL renderer and resolved by averaging the samples.

mod image;
mod program;
mod rasterizer;
mod sample_buffer;
mod texture;
mod triangle;

pub use image::RgbaImage;
pub use rasterizer::{RasterFrame, Rasterizer};
pub use texture::{Texture, TextureTable};
