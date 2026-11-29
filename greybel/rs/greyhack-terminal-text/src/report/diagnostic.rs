use std::fmt;
use std::ops::RangeInclusive;

use super::style_list::StyleList;

#[derive(Clone, PartialEq)]
pub(crate) enum DiagnosticKind {
    RowCount {
        rows: usize,
        explicit_breaks: usize,
        wraps: usize,
    },
    RightEdge {
        distance: f32,
    },
    LeftEdge {
        distance: f32,
    },
    Overlap {
        underlay: String,
        overlay: String,
        pairs: usize,
    },
    LiteralTag {
        tag: String,
    },
    SizeCap {
        tag: String,
        size: f32,
        cap: f32,
    },
    ExcessHeight {
        extra_height: f32,
        actual_height: f32,
        base_height: f32,
        is_overflow: bool,
    },
    ShortHeight {
        drawn_height: f32,
        rows: u16,
        row_height: f32,
        minimum_height: f32,
    },
}

pub(crate) struct LineDiagnostic {
    lines: RangeInclusive<usize>,
    kind: DiagnosticKind,
}

impl LineDiagnostic {
    pub(crate) fn new(line: usize, kind: DiagnosticKind) -> Self {
        Self {
            lines: line..=line,
            kind,
        }
    }

    pub(crate) fn merge_all(diagnostics: Vec<Self>) -> Vec<Self> {
        let mut result: Vec<Self> = Vec::new();

        for diagnostic in diagnostics {
            if let Some(previous) = result.iter_mut().find(|previous| {
                previous.kind == diagnostic.kind
                    && previous.lines.end().checked_add(1) == Some(*diagnostic.lines.start())
            }) {
                previous.lines = *previous.lines.start()..=*diagnostic.lines.end();
            } else {
                result.push(diagnostic);
            }
        }

        result
    }

    fn write_subject(
        formatter: &mut fmt::Formatter<'_>,
        lines: &RangeInclusive<usize>,
    ) -> fmt::Result {
        if lines.start() == lines.end() {
            write!(formatter, "Line {}", lines.start())
        } else {
            write!(formatter, "Lines {} to {}", lines.start(), lines.end())
        }
    }
}

impl fmt::Display for LineDiagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        Self::write_subject(formatter, &self.lines)?;

        match &self.kind {
            DiagnosticKind::RowCount {
                rows,
                explicit_breaks,
                wraps,
            } => match (explicit_breaks, wraps) {
                (0, 0) => write!(formatter, ": row count {rows}."),
                (_, 0) => write!(
                    formatter,
                    ": row count {rows}; explicit row breaks {explicit_breaks}."
                ),
                (0, _) => write!(formatter, ": row count {rows}; wraps {wraps}."),
                (_, _) => write!(
                    formatter,
                    ": row count {rows}; explicit row breaks {explicit_breaks}; wraps {wraps}."
                ),
            },
            DiagnosticKind::RightEdge { distance } => {
                write!(formatter, ": right edge overflow {} px.", distance.ceil())
            }
            DiagnosticKind::LeftEdge { distance } => {
                write!(formatter, ": left edge overflow {} px.", distance.ceil())
            }
            DiagnosticKind::Overlap {
                underlay,
                overlay,
                pairs,
            } => write!(
                formatter,
                ": {overlay} over {underlay}; overlapping glyph pairs {pairs}."
            ),
            DiagnosticKind::LiteralTag { tag } => {
                write!(formatter, ": TextMesh Pro shows `{tag}` as text.")
            }
            DiagnosticKind::SizeCap { tag, size, cap } => write!(
                formatter,
                ": `{tag}` size {}; Grey Hack size cap {}.",
                StyleList::format_number(*size),
                StyleList::format_number(*cap)
            ),
            DiagnosticKind::ExcessHeight {
                extra_height,
                actual_height,
                base_height,
                is_overflow,
            } => write!(
                formatter,
                ": vertical offsets add {} px; height {} px, {} px without them{}.",
                StyleList::format_number(*extra_height),
                StyleList::format_number(*actual_height),
                StyleList::format_number(*base_height),
                if *is_overflow {
                    "; the added height scrolls the window"
                } else {
                    ""
                }
            ),
            DiagnosticKind::ShortHeight {
                drawn_height,
                rows,
                row_height,
                minimum_height,
            } => {
                let gap = minimum_height - drawn_height;
                let fill_rows = f32::from(*rows) + (gap / row_height).ceil();

                write!(
                    formatter,
                    ": drawn height {} px; Grey Hack minimum line height {} px; gap {} px; fill row count {fill_rows} at \
                     row height {} px, each with a visible character.",
                    StyleList::format_number(*drawn_height),
                    StyleList::format_number(*minimum_height),
                    StyleList::format_number(gap),
                    StyleList::format_number(*row_height)
                )
            }
        }
    }
}
