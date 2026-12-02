use greybel_terminal_extension::{CanvasLayer, Command, CommandError, CommandLine, TerminalSize};

use crate::printed_line_table::{PrintedLineTable, ShownChange};
use crate::types::{Output, PrintOptions};

const NEW_LINE: char = '\n';

/// The printed lines of a terminal, plus what Greybel's terminal extension commands set: the canvas layer, the requested
/// text area size and scroll lock. Clearing the screen removes only the lines.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextScreen {
    line_table: PrintedLineTable,
    canvas_layer: CanvasLayer,
    size: Option<TerminalSize>,
    is_scroll_locked: bool,
}

impl TextScreen {
    #[must_use]
    pub fn lines(&self) -> &[String] {
        self.line_table.lines()
    }

    #[must_use]
    pub fn text(&self) -> String {
        self.line_table.text()
    }

    #[must_use]
    pub const fn canvas_layer(&self) -> &CanvasLayer {
        &self.canvas_layer
    }

    /// The text area size the program last requested with `resize`.
    #[must_use]
    pub const fn size(&self) -> Option<TerminalSize> {
        self.size
    }

    #[must_use]
    pub const fn is_scroll_locked(&self) -> bool {
        self.is_scroll_locked
    }

    pub fn apply(&mut self, batch: &[Output]) {
        for output in batch {
            match output {
                Output::Print { text, options } => {
                    self.print(text, *options);
                }
                Output::Clear => self.clear(),
            }
        }
    }

    #[must_use]
    pub fn has_commands(batch: &[Output]) -> bool {
        batch.iter().any(
            |output| matches!(output, Output::Print { text, .. } if Self::has_command_lines(text)),
        )
    }

    #[must_use]
    pub fn has_command_lines(text: &str) -> bool {
        text.split(NEW_LINE).any(CommandLine::is_line)
    }

    /// Command lines of the terminal extension are executed in order with the visible text instead of shown; a
    /// command that fails shows its error as a line. Returns the changes to the shown lines in the order they were made.
    pub fn print(&mut self, text: &str, options: PrintOptions) -> Vec<ShownChange> {
        let mut changes = Vec::new();

        if !Self::has_command_lines(text) {
            self.show(
                ShownChange::Text {
                    text: text.to_owned(),
                    options,
                },
                &mut changes,
            );

            return changes;
        }

        let mut visible: Vec<String> = Vec::new();
        let mut has_printed = false;

        for part in text.split(NEW_LINE) {
            let Some(commands) = CommandLine::read_commands(part) else {
                visible.push(part.to_owned());
                continue;
            };

            for (index, command) in commands.into_iter().enumerate() {
                let command = match command {
                    Ok(command) => command,
                    Err(error) => {
                        visible.push(CommandLine::describe_failure(index, None, &error));
                        continue;
                    }
                };

                if command.is_text_change() && !visible.is_empty() {
                    self.show(
                        Self::create_visible_change(
                            &visible,
                            options.replace && !has_printed,
                            true,
                        ),
                        &mut changes,
                    );
                    visible.clear();
                    has_printed = true;
                }

                if let Err(error) = self.execute(&command, &mut changes) {
                    visible.push(CommandLine::describe_failure(index, Some(&command), &error));
                }
            }
        }

        if !visible.is_empty() || (options.replace && !has_printed) {
            self.show(
                Self::create_visible_change(
                    &visible,
                    options.replace && !has_printed,
                    options.new_line,
                ),
                &mut changes,
            );
        }

        changes
    }

    /// Visible lines before a command that changes lines end their line, so the command counts them.
    fn create_visible_change(visible: &[String], replace: bool, new_line: bool) -> ShownChange {
        ShownChange::Text {
            text: visible.join("\n"),
            options: PrintOptions { new_line, replace },
        }
    }

    fn show(&mut self, change: ShownChange, changes: &mut Vec<ShownChange>) {
        self.line_table.apply(&change, str::to_owned);
        changes.push(change);
    }

    fn execute(
        &mut self,
        command: &Command,
        changes: &mut Vec<ShownChange>,
    ) -> Result<(), CommandError> {
        match command {
            Command::RemoveLines { count } => self.show(
                ShownChange::RemoveLines {
                    count: *count as usize,
                },
                changes,
            ),
            Command::ReplaceLine { index, text } => self.show(
                ShownChange::ReplaceLine {
                    index: *index as usize,
                    text: text.clone(),
                },
                changes,
            ),
            Command::ScrollLock { is_locked } => self.is_scroll_locked = *is_locked,
            Command::Resize { width, height } => {
                self.size = Some(TerminalSize::new(*width, *height));
            }
            command => return self.canvas_layer.apply(command),
        }

        Ok(())
    }

    pub fn clear(&mut self) {
        self.line_table.clear();
    }

    pub fn remove_lines_over(&mut self, limit: usize) -> usize {
        self.line_table.remove_lines_over(limit)
    }
}
