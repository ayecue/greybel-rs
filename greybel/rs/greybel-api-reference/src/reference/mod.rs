mod overview;
mod search;
mod section_writer;

use std::sync::OnceLock;

use section_writer::SectionWriter;

use crate::catalog::ApiCatalog;
use crate::code_highlighter::CodeHighlighter;
use crate::markdown::{LinkTable, MarkdownReader};
use crate::protocol::{Block, Overview, Render, Search, SearchResult, Section};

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
            links: LinkTable::from_container(catalog.container()),
            highlighter: CodeHighlighter::new(&catalog),
            overview: Overview::from_catalog(&catalog),
            sections: OnceLock::new(),
            catalog,
        }
    }

    #[must_use]
    pub const fn overview(&self) -> &Overview {
        &self.overview
    }

    #[must_use]
    pub fn sections(&self) -> &[Section] {
        self.sections.get_or_init(|| {
            SectionWriter::new(&self.catalog, &self.links, &self.highlighter).sections()
        })
    }

    #[must_use]
    pub fn search(&self, search: &Search<'_>) -> SearchResult {
        SearchResult::find(&self.catalog, search)
    }

    #[must_use]
    pub fn render(&self, render: &Render<'_>) -> Vec<Block> {
        MarkdownReader::new(&self.links, &self.highlighter).read(&render.markdown)
    }
}
