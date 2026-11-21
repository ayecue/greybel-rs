//! Builds a GreyScript API reference from metadata with Markdown descriptions, highlighted examples, and query
//! search. Page Markdown uses the same rendering. Use [`ApiReference::instance`] directly, serialize with
//! [`protocol::Section::markdown`], or serve duplex readers through [`Documentation`].

mod catalog;
mod code_highlighter;
mod documentation;
mod markdown;
pub mod protocol;
mod reference;
mod type_text;

pub use documentation::Documentation;
pub use reference::ApiReference;
