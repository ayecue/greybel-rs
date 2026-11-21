//! Markdown in both directions: [`MarkdownReader`] turns description Markdown into blocks, and the writer turns
//! sections back into Markdown for text-only consumers such as models.

mod code_block;
mod link_table;
mod reader;
mod table_state;
mod writer;

pub(crate) use link_table::LinkTable;
pub(crate) use reader::MarkdownReader;
