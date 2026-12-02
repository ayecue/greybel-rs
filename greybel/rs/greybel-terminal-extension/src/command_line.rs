use typecast_core::{Decode, Encode};
use typecast_termbase::{Termbase, TermbaseReader, TermbaseWriter};

use crate::{Command, CommandError, Response};

/// One printed line of Greybel's terminal extension: `ESC ] gb ;`, the minor of `schemas/terminal-extension` the line
/// is written with, a value in the termbase codec, then BEL. A program prints its commands in batches, one line each;
/// the extension answers a request with a response line through the terminal's input.
pub struct CommandLine;

impl CommandLine {
    /// The newest minor of `schemas/terminal-extension` major 1.
    pub const MINOR: u16 = 0;
    pub const PREFIX: &str = "\u{1b}]gb;";
    /// Printed before requests so terminals without the extension show an empty line instead of the command.
    pub const PROBE: &str = "<alpha=#00>";
    pub const SUFFIX: char = '\u{7}';
    pub const VERSION: u32 = 1;

    #[must_use]
    pub fn is_line(line: &str) -> bool {
        Self::strip(line).is_some()
    }

    #[must_use]
    pub fn write_commands(commands: &[Command]) -> String {
        Self::write(commands)
    }

    /// `None` when `line` isn't a command line, so it stays terminal text. Otherwise the commands in order; a line
    /// whose encoding is invalid ends with that error after the commands before it.
    #[must_use]
    pub fn read_commands(line: &str) -> Option<Vec<Result<Command, CommandError>>> {
        let body = Self::strip(line)?;
        let mut reader = match Self::open(body) {
            Ok(reader) => reader,
            Err(error) => return Some(vec![Err(error)]),
        };
        let count = match reader.read_length() {
            Ok(count) => count,
            Err(error) => return Some(vec![Err(Self::create_encoding_error(&error))]),
        };
        let mut commands = Vec::with_capacity(count.min(reader.unread_len()));

        for _ in 0..count {
            match <Command as Decode<Termbase>>::decode(&mut reader) {
                Ok(command) => commands.push(Ok(command)),
                Err(error) => {
                    commands.push(Err(Self::create_encoding_error(&error)));

                    return Some(commands);
                }
            }
        }

        if let Err(error) = reader.verify_end() {
            commands.push(Err(Self::create_encoding_error(&error)));
        }

        Some(commands)
    }

    #[must_use]
    pub fn write_response(response: &Response) -> String {
        Self::write(response)
    }

    /// `None` when `line` isn't a response line.
    #[must_use]
    pub fn read_response(line: &str) -> Option<Result<Response, CommandError>> {
        let body = Self::strip(line)?;

        Some(Self::open(body).and_then(|mut reader| {
            let response = <Response as Decode<Termbase>>::decode(&mut reader)
                .map_err(|error| Self::create_encoding_error(&error))?;

            reader
                .verify_end()
                .map_err(|error| Self::create_encoding_error(&error))?;

            Ok(response)
        }))
    }

    /// What a terminal shows for a command it can't execute, so the mistake is visible: `index` counts the commands
    /// of the line from 0.
    #[must_use]
    pub fn describe_failure(
        index: usize,
        command: Option<&Command>,
        error: &CommandError,
    ) -> String {
        match command {
            Some(command) => format!(
                "terminal extension: command {index} ({}): {error}",
                command.name()
            ),
            None => format!("terminal extension: command {index}: {error}"),
        }
    }

    fn write<T: Encode<Termbase> + ?Sized>(value: &T) -> String {
        let mut writer = TermbaseWriter::new();

        writer.set_minor(Self::MINOR);
        writer.write_varuint(u64::from(Self::MINOR));
        value
            .encode(&mut writer)
            .expect("every command of this minor encodes");

        let mut line = String::with_capacity(Self::PREFIX.len() + writer.as_str().len() + 1);

        line.push_str(Self::PREFIX);
        line.push_str(writer.as_str());
        line.push(Self::SUFFIX);

        line
    }

    fn open(body: &str) -> Result<TermbaseReader<'_>, CommandError> {
        let mut reader = TermbaseReader::new(body);
        let minor = reader
            .read_varuint()
            .map_err(|error| Self::create_encoding_error(&error))?;

        if minor > u64::from(Self::MINOR) {
            return Err(CommandError::Minor(minor));
        }

        Ok(reader.with_minor(u16::try_from(minor).unwrap_or(Self::MINOR)))
    }

    /// The decoding failure itself, such as `no variant 99 of \`Command\``, as the message hook words it.
    fn create_encoding_error(error: &typecast_termbase::Error) -> CommandError {
        CommandError::Encoding(match error {
            typecast_termbase::Error::Decode(failure) => failure.to_string(),
            error => error.to_string(),
        })
    }

    fn strip(line: &str) -> Option<&str> {
        line.strip_prefix(Self::PROBE)
            .unwrap_or(line)
            .strip_prefix(Self::PREFIX)?
            .strip_suffix(Self::SUFFIX)
    }
}
