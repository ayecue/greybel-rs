use std::collections::BTreeMap;
use std::fmt::Write as _;

use greybel_terminal_extension::{Command, CommandLine};

/// The terminal-extension commands a run printed, decoded from their command lines, for `run`'s `commands`.
#[derive(Debug, Clone, Default)]
pub struct CommandLog {
    line_count: usize,
    /// Characters of the command lines, counted as Grey Hack counts terminal output.
    unit_count: usize,
    kind_counts: BTreeMap<&'static str, usize>,
    invalid_count: usize,
    samples: Vec<String>,
}

impl CommandLog {
    /// Lists of up to this many items are shown in full, longer ones as their length.
    const LIST_LIMIT: usize = 8;
    const SAMPLE_LIMIT: usize = 12;

    pub const fn new() -> Self {
        Self {
            line_count: 0,
            unit_count: 0,
            kind_counts: BTreeMap::new(),
            invalid_count: 0,
            samples: Vec::new(),
        }
    }

    pub fn record_text(&mut self, text: &str) {
        for line in text.split('\n') {
            let Some(commands) = CommandLine::read_commands(line) else {
                continue;
            };

            self.line_count += 1;
            self.unit_count += line.encode_utf16().count();

            for command in commands {
                match command {
                    Ok(command) => {
                        *self.kind_counts.entry(command.name()).or_default() += 1;

                        if self.samples.len() < Self::SAMPLE_LIMIT {
                            self.samples.push(Self::describe(&command));
                        }
                    }
                    Err(error) => {
                        self.invalid_count += 1;

                        if self.samples.len() < Self::SAMPLE_LIMIT {
                            self.samples.push(format!("invalid: {error}"));
                        }
                    }
                }
            }
        }
    }

    pub fn format(&self) -> String {
        if self.line_count == 0 {
            return "\n\nTerminal-extension commands: none.".to_owned();
        }

        let kinds: Vec<String> = self
            .kind_counts
            .iter()
            .map(|(kind, count)| format!("{kind} {count}"))
            .collect();
        let mut text = format!(
            "\n\nTerminal-extension commands: {} {} of {} characters; {}.",
            self.line_count,
            if self.line_count == 1 {
                "line"
            } else {
                "lines"
            },
            self.unit_count,
            kinds.join(", ")
        );

        if self.invalid_count > 0 {
            let _ = write!(
                text,
                " {} {} ended with an invalid encoding.",
                self.invalid_count,
                if self.invalid_count == 1 {
                    "line"
                } else {
                    "lines"
                }
            );
        }

        let _ = write!(text, "\nThe first {} commands:", self.samples.len());

        for sample in &self.samples {
            let _ = write!(text, "\n- {sample}");
        }

        text
    }

    /// `kind field=value ...`, with long lists as their length.
    fn describe(command: &Command) -> String {
        let list = |items: &[String]| {
            if items.len() > Self::LIST_LIMIT {
                format!("<{} items>", items.len())
            } else {
                format!("[{}]", items.join(", "))
            }
        };
        let numbers =
            |values: &[u16]| list(&values.iter().map(ToString::to_string).collect::<Vec<_>>());
        let fields = match command {
            Command::Palette { colors } => format!(
                "colors={}",
                list(
                    &colors
                        .iter()
                        .map(|color| format!("{color:08x}"))
                        .collect::<Vec<_>>()
                )
            ),
            Command::Frame { canvas, pixels } => {
                format!("canvas={canvas} pixels={}", numbers(pixels))
            }
            Command::Patch {
                canvas,
                area,
                pixels,
            } => format!("canvas={canvas} area={area:?} pixels={}", numbers(pixels)),
            Command::Image {
                image,
                width,
                height,
                pixels,
            } => format!(
                "image={image} width={width} height={height} pixels={}",
                numbers(pixels)
            ),
            Command::ColumnBatch {
                canvas,
                image,
                columns,
            } => format!(
                "canvas={canvas} image={image} columns={}",
                list(
                    &columns
                        .iter()
                        .map(|column| format!("{column:?}"))
                        .collect::<Vec<_>>()
                )
            ),
            Command::SpanBatch {
                canvas,
                image,
                spans,
            } => format!(
                "canvas={canvas} image={image} spans={}",
                list(
                    &spans
                        .iter()
                        .map(|span| format!("{span:?}"))
                        .collect::<Vec<_>>()
                )
            ),
            Command::LineBatch { canvas, lines } => format!(
                "canvas={canvas} lines={}",
                list(
                    &lines
                        .iter()
                        .map(|line| format!("{line:?}"))
                        .collect::<Vec<_>>()
                )
            ),
            command => format!("{command:?}")
                .split_once(" { ")
                .and_then(|(_, fields)| fields.strip_suffix(" }"))
                .unwrap_or_default()
                .to_owned(),
        };

        format!("{} {fields}", command.name())
    }
}
