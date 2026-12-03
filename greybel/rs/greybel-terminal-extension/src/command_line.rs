use std::borrow::Cow;

use miniz_oxide::deflate::compress_to_vec;
use miniz_oxide::inflate::{TINFLStatus, decompress_to_vec_with_limit};
use typecast_binary::{Binary, BinaryReader, BinaryWriter};
use typecast_core::{Decode, Encode};
use typecast_termbase::{Termbase, TermbaseReader, TermbaseWriter};

use crate::batch_line::{BatchLine, FrameError};
use crate::{CanvasLayer, Command, CommandError, Response};

/// One printed line of Greybel's terminal extension in the [`BatchLine`] frame. Its header is the minor of
/// `schemas/terminal-extension` the line is written with, the compression and the count of commands; a compressed line
/// adds the count of its bytes. A program prints its commands in batches, one line each; the extension responds to a
/// request with a response line, which carries one response, through the terminal's input. Writes lines with the
/// compression it is built with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CommandLine {
    compression: Compression,
}

/// How a line carries its batch, as the header's second number.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Compression {
    /// 0: the commands' numbers and strings in the termbase codec.
    #[default]
    None,
    /// 1: the header adds a count of bytes, the numbers are empty, and the strings are the count and the
    /// commands in the binary codec, compressed as raw DEFLATE (RFC 1951) at `level` 0 (stored) to 9 (smallest),
    /// packed 15 bits per termbase unit.
    Deflate { level: u8 },
}

/// The numbers of a line's header after its minor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Header {
    compression: u64,
    count: u64,
    /// Only, and always, with compression 1.
    byte_count: Option<u64>,
}

impl Compression {
    const DEFLATE: u64 = 1;
    const MAX_LEVEL: u8 = 9;
    const NONE: u64 = 0;
}

impl Header {
    fn create_error(&self) -> CommandError {
        match self.compression {
            Compression::NONE | Compression::DEFLATE => CommandError::HeaderLength {
                compression: self.compression,
            },
            compression => CommandError::Compression(compression),
        }
    }
}

impl CommandLine {
    /// Bytes a compressed batch may inflate to, so a short line can't claim more memory than canvases and images
    /// may use.
    const INFLATED_LIMIT: usize = CanvasLayer::MEMORY_LIMIT;
    /// The newest minor of `schemas/terminal-extension` major 1.
    pub const MINOR: u16 = 0;
    pub const PROMPT_END: &str = "</size>";
    /// Before a request line in a `user_input` prompt, with `PROMPT_END` after it: a terminal without the extension
    /// shows the line at size 0, which takes no space, and the prompt's text after it.
    pub const PROMPT_START: &str = "<size=0>";
    pub const VERSION: u32 = 1;

    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// # Panics
    ///
    /// When the DEFLATE level is above 9.
    #[must_use]
    pub fn with_compression(mut self, compression: Compression) -> Self {
        if let Compression::Deflate { level } = compression {
            assert!(
                level <= Compression::MAX_LEVEL,
                "DEFLATE levels are 0 to 9, not {level}"
            );
        }

        self.compression = compression;

        self
    }

    #[must_use]
    pub fn write(&self, commands: &[Command]) -> String {
        let mut writer = TermbaseWriter::new();

        writer.set_minor(Self::MINOR);

        match self.compression {
            Compression::None => {
                for command in commands {
                    Encode::<Termbase>::encode(command, &mut writer)
                        .expect("every command of this minor encodes");
                }

                Self::finish(&[Compression::NONE, commands.len() as u64], &writer)
            }
            Compression::Deflate { level } => {
                let mut binary = BinaryWriter::new();

                binary.set_minor(Self::MINOR);
                Encode::<Binary>::encode(commands, &mut binary)
                    .expect("every command of this minor encodes");

                let deflate_stream = compress_to_vec(&binary.into_bytes(), level);

                writer.write_packed_bytes(&deflate_stream);

                Self::finish(
                    &[
                        Compression::DEFLATE,
                        commands.len() as u64,
                        deflate_stream.len() as u64,
                    ],
                    &writer,
                )
            }
        }
    }

    #[must_use]
    pub fn is_line(line: &str) -> bool {
        BatchLine::strip(line).is_some()
    }

    /// The request line of a `user_input` prompt, from `PREFIX` to the first `SUFFIX` after it; `None` for a prompt
    /// without one.
    #[must_use]
    pub fn find_prompt_line(prompt: &str) -> Option<&str> {
        let start = prompt.find(BatchLine::PREFIX)?;
        let end = start + prompt[start..].find(BatchLine::SUFFIX)?;

        Some(&prompt[start..=end])
    }

    /// The text of a request prompt that a terminal without the extension shows: without the request line and the
    /// markup around it.
    #[must_use]
    pub fn remove_prompt_line(prompt: &str) -> Cow<'_, str> {
        let Some(line) = Self::find_prompt_line(prompt) else {
            return Cow::Borrowed(prompt);
        };
        let request = format!("{}{line}{}", Self::PROMPT_START, Self::PROMPT_END);

        Cow::Owned(prompt.replacen(&request, "", 1))
    }

    /// The prompt that sends `line` as a request, with `text` shown by a terminal without the extension.
    #[must_use]
    pub fn write_prompt(line: &str, text: &str) -> String {
        format!("{}{line}{}{text}", Self::PROMPT_START, Self::PROMPT_END)
    }

    /// A line of `commands` without compression.
    #[must_use]
    pub fn write_commands(commands: &[Command]) -> String {
        Self::new().write(commands)
    }

    /// The commands of a line, either compression. A failure to decode a command ends the list after it.
    #[must_use]
    pub fn read_commands(line: &str) -> Option<Vec<Result<Command, CommandError>>> {
        let body = BatchLine::strip(line)?;

        Some(match Self::open(body) {
            Ok((header, reader)) => match header {
                Header {
                    compression: Compression::NONE,
                    count,
                    byte_count: None,
                } => Self::read_termbase_commands(count, reader),
                Header {
                    compression: Compression::DEFLATE,
                    count,
                    byte_count: Some(byte_count),
                } => Self::read_deflate_commands(count, byte_count, reader),
                header => vec![Err(header.create_error())],
            },
            Err(error) => vec![Err(error)],
        })
    }

    #[must_use]
    pub fn write_response(response: &Response) -> String {
        let mut writer = TermbaseWriter::new();

        writer.set_minor(Self::MINOR);
        Encode::<Termbase>::encode(response, &mut writer)
            .expect("every response of this minor encodes");

        Self::finish(&[Compression::NONE, 1], &writer)
    }

    #[must_use]
    pub fn read_response(line: &str) -> Option<Result<Response, CommandError>> {
        let body = BatchLine::strip(line)?;

        Some(Self::open(body).and_then(|(header, mut reader)| {
            if header.compression != Compression::NONE {
                return Err(CommandError::Compression(header.compression));
            }

            if header.byte_count.is_some() {
                return Err(header.create_error());
            }

            if header.count != 1 {
                return Err(CommandError::ResponseCount(header.count));
            }

            let response = <Response as Decode<Termbase>>::decode(&mut reader)
                .map_err(Self::create_encoding_error)?;

            reader.verify_end().map_err(Self::create_encoding_error)?;

            Ok(response)
        }))
    }

    /// Without the failing command, the command the error names.
    #[must_use]
    pub fn describe_failure(
        index: usize,
        command: Option<&Command>,
        error: &CommandError,
    ) -> String {
        match command.map(Command::name).or_else(|| error.command()) {
            Some(name) => format!("terminal extension: command {index} ({name}): {error}"),
            None => format!("terminal extension: command {index}: {error}"),
        }
    }

    fn read_termbase_commands(
        count: u64,
        mut reader: TermbaseReader<'_>,
    ) -> Vec<Result<Command, CommandError>> {
        let capacity = usize::try_from(count).map_or(0, |count| count.min(reader.unread_values()));
        let mut commands = Vec::with_capacity(capacity);

        for _ in 0..count {
            match <Command as Decode<Termbase>>::decode(&mut reader) {
                Ok(command) => commands.push(Ok(command)),
                Err(error) => {
                    commands.push(Err(Self::create_encoding_error(error)));

                    return commands;
                }
            }
        }

        if let Err(error) = reader.verify_end() {
            commands.push(Err(Self::create_encoding_error(error)));
        }

        commands
    }

    fn read_deflate_commands(
        count: u64,
        byte_count: u64,
        mut reader: TermbaseReader<'_>,
    ) -> Vec<Result<Command, CommandError>> {
        if reader.unread_values() > 0 {
            return vec![Err(CommandError::CompressedValues)];
        }

        let minor = reader.minor();
        let deflate_stream = match usize::try_from(byte_count)
            .map_err(|_| {
                typecast_termbase::Error::Decode(typecast_termbase::DecodeFailure::IntegerOverflow)
            })
            .and_then(|count| reader.read_packed_bytes(count))
            .and_then(|bytes| reader.verify_end().map(|()| bytes))
        {
            Ok(deflate_stream) => deflate_stream,
            Err(error) => return vec![Err(Self::create_encoding_error(error))],
        };
        let bytes = match decompress_to_vec_with_limit(&deflate_stream, Self::INFLATED_LIMIT) {
            Ok(bytes) => bytes,
            Err(error) if error.status == TINFLStatus::HasMoreOutput => {
                return vec![Err(CommandError::InflatedLimit(Self::INFLATED_LIMIT))];
            }
            Err(_) => return vec![Err(CommandError::Deflate)],
        };
        let mut reader = BinaryReader::new(&bytes).with_minor(minor);
        let batch_count = match reader.read_length() {
            Ok(batch_count) => batch_count,
            Err(error) => return vec![Err(Self::create_binary_error(error))],
        };

        if u64::try_from(batch_count).ok() != Some(count) {
            return vec![Err(CommandError::CommandCount {
                header: count,
                batch: batch_count,
            })];
        }

        let count = batch_count;
        let mut commands = Vec::with_capacity(count.min(reader.unread_len()));

        for _ in 0..count {
            match <Command as Decode<Binary>>::decode(&mut reader) {
                Ok(command) => commands.push(Ok(command)),
                Err(error) => {
                    commands.push(Err(Self::create_binary_error(error)));

                    return commands;
                }
            }
        }

        if let Err(error) = reader.verify_end() {
            commands.push(Err(Self::create_binary_error(error)));
        }

        commands
    }

    fn finish(header: &[u64], writer: &TermbaseWriter) -> String {
        BatchLine::write(Self::MINOR, header, writer.values(), writer.buffer())
    }

    /// The header and a reader of the numbers and strings of `body`.
    fn open(body: &str) -> Result<(Header, TermbaseReader<'_>), CommandError> {
        let (numbers, reader) =
            BatchLine::open(body, Self::MINOR).map_err(|error| match error {
                FrameError::Separator => CommandError::Separator,
                FrameError::Header(header) => CommandError::Header(header),
                FrameError::Minor { minor, .. } => CommandError::Minor(minor),
                FrameError::Encoding(message) => CommandError::Encoding(message),
            })?;
        let header = match numbers[..] {
            [compression, count] => Header {
                compression,
                count,
                byte_count: None,
            },
            [compression, count, byte_count] => Header {
                compression,
                count,
                byte_count: Some(byte_count),
            },
            _ => return Err(CommandError::Header(BatchLine::header(body).to_owned())),
        };

        Ok((header, reader))
    }

    fn create_encoding_error(error: typecast_termbase::Error) -> CommandError {
        match error {
            typecast_termbase::Error::Decode(failure) => {
                CommandError::Encoding(failure.to_string())
            }
            typecast_termbase::Error::Field(failure) => CommandError::Field {
                command: failure.variant.and_then(Command::find_name),
                message: failure.message,
            },
            error => CommandError::Encoding(error.to_string()),
        }
    }

    fn create_binary_error(error: typecast_binary::Error) -> CommandError {
        CommandError::Binary(match error {
            typecast_binary::Error::Decode(failure) => failure.to_string(),
            error => error.to_string(),
        })
    }
}
