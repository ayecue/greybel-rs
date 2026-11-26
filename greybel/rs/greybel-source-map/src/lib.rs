//! All line numbers are 1-based.

#[cfg(feature = "json")]
mod line_map;
mod location;
mod mapping;
mod source_map;
mod splice;

#[cfg(feature = "json")]
pub use line_map::LineMap;
pub use location::Location;
pub use mapping::Mapping;
pub use source_map::SourceMap;
