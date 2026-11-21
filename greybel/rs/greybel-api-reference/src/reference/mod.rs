mod overview;
mod search;
mod section_writer;

use std::sync::OnceLock;

use section_writer::SectionWriter;

use crate::catalog::ApiCatalog;
use crate::code_highlighter::CodeHighlighter;
use crate::markdown::{LinkTable, MarkdownReader};
use crate::protocol::{Block, Overview, Render, Search, SearchResult, Section};

/// The GreyScript API reference: its table of contents, type sections, search, and Markdown rendering with resolved
/// links and highlighted code. [`Documentation`](crate::Documentation) serves the same results to duplex readers.
pub struct ApiReference {
    catalog: ApiCatalog,
    links: LinkTable,
    highlighter: CodeHighlighter,
    overview: Overview,
    sections: OnceLock<Vec<Section>>,
}

impl ApiReference {
    /// The process-wide reference; the bundled API data never changes.
    #[must_use]
    pub fn instance() -> &'static Self {
        static INSTANCE: OnceLock<ApiReference> = OnceLock::new();

        INSTANCE.get_or_init(Self::new)
    }

    fn new() -> Self {
        let catalog = ApiCatalog::new();

        Self {
            links: LinkTable::of(catalog.container()),
            highlighter: CodeHighlighter::new(&catalog),
            overview: Overview::of(&catalog),
            sections: OnceLock::new(),
            catalog,
        }
    }

    /// Tags, types, and member names.
    #[must_use]
    pub const fn overview(&self) -> &Overview {
        &self.overview
    }

    /// One section per documented type, sorted by lowercase name; built on first use.
    #[must_use]
    pub fn sections(&self) -> &[Section] {
        self.sections.get_or_init(|| {
            SectionWriter::new(&self.catalog, &self.links, &self.highlighter).sections()
        })
    }

    /// Types and members whose names contain the query, ignoring case.
    #[must_use]
    pub fn search(&self, search: &Search<'_>) -> SearchResult {
        SearchResult::of(&self.catalog, search)
    }

    /// The blocks of `render`'s Markdown.
    #[must_use]
    pub fn render(&self, render: &Render<'_>) -> Vec<Block> {
        MarkdownReader::new(&self.links, &self.highlighter).read(&render.markdown)
    }
}
