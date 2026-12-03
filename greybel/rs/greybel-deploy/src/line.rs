use greybel_terminal_extension::{BatchLine, CommandLine, FrameError};
use typecast_core::{Decode, Encode};
use typecast_termbase::{Termbase, TermbaseWriter};

use crate::schema::Command;

/// The lines between Greybel and the deploy script in the [`BatchLine`] frame with `schemas/deploy`'s minor and
/// compression 0. Greybel sends batches of commands as the script's input, split into parts when longer than
/// [`Self::PART_LIMIT`]; the script's prompts carry a batch of responses, and its progress lines a batch of `Progress`.
pub struct DeployLine;

/// A command with its numbers and strings, so a batch is measured before its line is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedCommand {
    pub command: Command,
    numbers: String,
    strings: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LineError {
    #[error("the deploy script's text has no line")]
    Missing,
    #[error("the deploy script's line: {0}")]
    Frame(#[from] FrameError),
}

impl EncodedCommand {
    #[must_use]
    pub fn new(command: Command) -> Self {
        let mut writer = TermbaseWriter::new();

        writer.set_minor(DeployLine::MINOR);
        Encode::<Termbase>::encode(&command, &mut writer)
            .expect("every command of this minor encodes");

        Self {
            numbers: writer.values().to_owned(),
            strings: writer.buffer().to_owned(),
            command,
        }
    }

    /// Bytes of UTF-8 the command adds to a batch line, with the comma before its numbers.
    #[must_use]
    pub fn size(&self) -> usize {
        self.numbers.len() + 1 + self.strings.len()
    }
}

impl DeployLine {
    /// Starts the last part of a split line.
    pub const LAST_PART: char = '-';
    /// The newest minor of `schemas/deploy` major 1.
    pub const MINOR: u16 = 0;
    /// Starts every part of a split line but the last.
    pub const PART: char = '+';
    /// Bytes of UTF-8 per input of the script. Grey Hack drops a network message over 4 MiB, and an input travels as
    /// UTF-8, gzip, then base64 in JSON: 2 MiB of characters that gzip can't shrink stay below 2.9 MB.
    pub const PART_LIMIT: usize = 2 * 1024 * 1024;

    /// Bytes of UTF-8 of a batch line of `count` commands without the commands.
    #[must_use]
    pub fn frame_size(count: usize) -> usize {
        BatchLine::write(Self::MINOR, &[0, count as u64], "", "").len()
    }

    #[must_use]
    pub fn write(commands: &[EncodedCommand]) -> String {
        let numbers: Vec<&str> = commands
            .iter()
            .map(|command| command.numbers.as_str())
            .collect();
        let strings: String = commands
            .iter()
            .map(|command| command.strings.as_str())
            .collect();

        BatchLine::write(
            Self::MINOR,
            &[0, commands.len() as u64],
            &numbers.join(","),
            &strings,
        )
    }

    /// A line of `values`, such as the script's responses and progress.
    #[must_use]
    pub fn encode<T: Encode<Termbase>>(values: &[T]) -> String {
        BatchLine::encode(Self::MINOR, values)
    }

    /// The values of `text`: a line, or a prompt that carries one.
    pub fn read<T: Decode<Termbase>>(text: &str) -> Result<Vec<T>, LineError> {
        let line = if BatchLine::strip(text).is_some() {
            text
        } else {
            CommandLine::find_prompt_line(text).ok_or(LineError::Missing)?
        };

        Ok(BatchLine::decode(line, Self::MINOR)?)
    }

    /// The inputs that carry `line`: the line itself, or parts of at most [`Self::PART_LIMIT`] bytes, each but the last
    /// starting with [`Self::PART`] and the last with [`Self::LAST_PART`].
    #[must_use]
    pub fn split(line: &str) -> Vec<String> {
        if line.len() <= Self::PART_LIMIT {
            return vec![line.to_owned()];
        }

        let mut parts = Vec::new();
        let mut remainder = line;

        while !remainder.is_empty() {
            let mut end = remainder.len().min(Self::PART_LIMIT - 1);

            while !remainder.is_char_boundary(end) {
                end -= 1;
            }

            let marker = if end == remainder.len() {
                Self::LAST_PART
            } else {
                Self::PART
            };

            parts.push(format!("{marker}{}", &remainder[..end]));
            remainder = &remainder[end..];
        }

        parts
    }
}
