use std::fmt::Write as _;

use greybel_core::Position;
use greybel_documents::Uri;
use greybel_type_analyzer::{CallHierarchyCall, DocumentSymbol, Hover, SymbolKind};

use super::index::IndexedSymbol;
use super::{CallDirection, CodeProject};

/// Formats symbols, their types and calls as tool text.
pub struct SymbolText<'p> {
    project: &'p CodeProject,
}

impl<'p> SymbolText<'p> {
    pub const fn new(project: &'p CodeProject) -> Self {
        Self { project }
    }

    pub fn kind_name(kind: SymbolKind) -> &'static str {
        match kind {
            SymbolKind::Variable => "variable",
            SymbolKind::Function => "function",
            SymbolKind::Property => "property",
            SymbolKind::File => "file",
            SymbolKind::Type => "type",
            SymbolKind::Class => "class",
            SymbolKind::Enum => "enum",
            SymbolKind::EnumMember => "enum member",
        }
    }

    /// The first line of the hover text at `position`.
    pub fn signature(&self, uri: &Uri, position: Position) -> Option<String> {
        let hover = self.project.analyzer().hover(uri, position)?;

        hover.text.lines().next().map(str::to_owned)
    }

    /// `name_path` followed by the part of the hover signature after the symbol's own name.
    pub fn describe_name(&self, name_path: &str, uri: &Uri, position: Position) -> String {
        let leaf = name_path.rsplit('.').next().unwrap_or(name_path);

        match self.signature(uri, position) {
            Some(signature) => match signature.strip_prefix(leaf) {
                Some(tail) => format!("{name_path}{tail}"),
                None => format!("{name_path} ({signature})"),
            },
            None => name_path.to_owned(),
        }
    }

    pub fn write_tree(
        &self,
        uri: &Uri,
        symbols: &[DocumentSymbol],
        depth: usize,
        text: &mut String,
    ) {
        for symbol in symbols {
            let lines = if symbol.range.start.line == symbol.range.end.line {
                format!("line {}", symbol.range.start.line)
            } else {
                format!(
                    "lines {}-{}",
                    symbol.range.start.line, symbol.range.end.line
                )
            };

            let _ = writeln!(
                text,
                "{}{} {}  ({lines})",
                "  ".repeat(depth),
                Self::kind_name(symbol.kind),
                self.describe_name(
                    &symbol.name,
                    uri,
                    IndexedSymbol::leaf_position(
                        symbol.selection_range,
                        symbol.name.rsplit('.').next().unwrap_or(&symbol.name)
                    )
                )
            );

            self.write_tree(uri, &symbol.children, depth + 1, text);
        }
    }

    pub fn write_match(&self, symbol: &IndexedSymbol, include_code: bool, text: &mut String) {
        let _ = writeln!(
            text,
            "{} {} at {}",
            Self::kind_name(symbol.kind),
            self.describe_name(&symbol.name_path, &symbol.uri, symbol.name_position()),
            CodeProject::place(&symbol.uri, symbol.name_position())
        );

        let description = self
            .project
            .analyzer()
            .hover(&symbol.uri, symbol.name_position())
            .and_then(|hover| hover.documentation)
            .and_then(|documentation| documentation.description);

        if let Some(description) = description.as_deref().and_then(|text| text.lines().next()) {
            let _ = writeln!(text, "  {description}");
        }

        if include_code
            && let Some(code) =
                self.project
                    .slice(&symbol.uri, symbol.range.start, symbol.range.end)
        {
            let _ = writeln!(text, "```greyscript\n{code}\n```");
        }
    }

    pub fn hover_text(hover: &Hover) -> String {
        let mut text = hover.text.clone();

        if let Some(documentation) = &hover.documentation {
            if let Some(description) = &documentation.description {
                let _ = write!(text, "\n\n{description}");
            }

            for example in &documentation.examples {
                let _ = write!(text, "\n\nExample:\n```greyscript\n{example}\n```");
            }
        }

        text
    }

    pub fn write_call(
        uri: &Uri,
        call: &CallHierarchyCall,
        direction: CallDirection,
        text: &mut String,
    ) {
        let sites_uri = match direction {
            CallDirection::Callers => &call.item.uri,
            CallDirection::Callees => uri,
        };
        let sites: Vec<String> = call
            .ranges
            .iter()
            .map(|range| CodeProject::place(sites_uri, range.start))
            .collect();

        let _ = writeln!(
            text,
            "  {} {} at {}; calls at {}",
            Self::kind_name(call.item.kind),
            call.item.name,
            CodeProject::place(&call.item.uri, call.item.selection_range.start),
            sites.join(", ")
        );
    }
}
