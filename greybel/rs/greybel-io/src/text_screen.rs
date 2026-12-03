use greybel_terminal_extension::{CanvasLayer, Command, CommandError, CommandLine, TerminalSize};

use crate::output_line_table::{LineChange, OutputLineTable};
use crate::types::{Output, PrintOptions};

const NEW_LINE: char = '\n';

/// Clearing removes output lines but retains the terminal-extension state.
#[derive(Debug, Clone, PartialEq)]
pub struct TextScreen {
    line_table: OutputLineTable,
    canvas_layer: CanvasLayer,
    size: Option<TerminalSize>,
    is_scroll_lock_active: bool,
    is_extension_active: bool,
}

impl Default for TextScreen {
    fn default() -> Self {
        Self {
            line_table: OutputLineTable::default(),
            canvas_layer: CanvasLayer::default(),
            size: None,
            is_scroll_lock_active: false,
            is_extension_active: true,
        }
    }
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

    #[must_use]
    pub const fn size(&self) -> Option<TerminalSize> {
        self.size
    }

    #[must_use]
    pub const fn is_scroll_lock_active(&self) -> bool {
        self.is_scroll_lock_active
    }

    #[must_use]
    pub const fn is_extension_active(&self) -> bool {
        self.is_extension_active
    }

    /// A vanilla Grey Hack terminal prints command lines as text instead of executing them.
    pub fn set_extension_active(&mut self, is_active: bool) {
        self.is_extension_active = is_active;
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

    /// Canvas `show` commands in the batch's command lines.
    #[must_use]
    pub fn count_shows(batch: &[Output]) -> usize {
        batch
            .iter()
            .filter_map(|output| match output {
                Output::Print { text, .. } => Some(text),
                Output::Clear => None,
            })
            .flat_map(|text| text.split(NEW_LINE))
            .filter_map(CommandLine::read_commands)
            .flatten()
            .filter(|command| matches!(command, Ok(Command::Show { .. })))
            .count()
    }

    #[must_use]
    pub fn has_command_lines(text: &str) -> bool {
        text.split(NEW_LINE).any(CommandLine::is_line)
    }

    /// Terminal-extension command failures become visible lines.
    pub fn print(&mut self, text: &str, options: PrintOptions) -> Vec<LineChange> {
        let mut changes = Vec::new();

        if !self.is_extension_active || !Self::has_command_lines(text) {
            self.show(
                LineChange::Text {
                    text: text.to_owned(),
                    options,
                },
                &mut changes,
            );

            return changes;
        }

        let mut visible: Vec<String> = Vec::new();
        let mut has_visible_text = false;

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
                            options.replace && !has_visible_text,
                            true,
                        ),
                        &mut changes,
                    );
                    visible.clear();
                    has_visible_text = true;
                }

                if let Err(error) = self.execute(&command, &mut changes) {
                    visible.push(CommandLine::describe_failure(index, Some(&command), &error));
                }
            }
        }

        if !visible.is_empty() || (options.replace && !has_visible_text) {
            self.show(
                Self::create_visible_change(
                    &visible,
                    options.replace && !has_visible_text,
                    options.new_line,
                ),
                &mut changes,
            );
        }

        changes
    }

    /// Visible lines before a command that changes lines end their line, so the command counts them.
    fn create_visible_change(visible: &[String], replace: bool, new_line: bool) -> LineChange {
        LineChange::Text {
            text: visible.join("\n"),
            options: PrintOptions { new_line, replace },
        }
    }

    fn show(&mut self, change: LineChange, changes: &mut Vec<LineChange>) {
        self.line_table.apply(&change, str::to_owned);
        changes.push(change);
    }

    fn execute(
        &mut self,
        command: &Command,
        changes: &mut Vec<LineChange>,
    ) -> Result<(), CommandError> {
        match command {
            Command::RemoveLines { count } => self.show(
                LineChange::RemoveLines {
                    count: *count as usize,
                },
                changes,
            ),
            Command::ReplaceLine { index, text } => self.show(
                LineChange::ReplaceLine {
                    index: *index as usize,
                    text: text.clone(),
                },
                changes,
            ),
            Command::ScrollLock { is_locked } => self.is_scroll_lock_active = *is_locked,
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
