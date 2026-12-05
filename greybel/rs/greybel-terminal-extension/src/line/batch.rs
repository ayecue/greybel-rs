use typecast_core::{Decode, Encode};
use typecast_termbase::{Termbase, TermbaseReader, TermbaseWriter};

/// The frame of Greybel's lines in the termbase codec, for any schema: `ESC ] gb ;`, the header, `|`, the numbers,
/// `|`, the strings, then BEL. The header is decimal numbers separated by commas, the first the minor of the schema
/// the line is written with; the schema's line type decides the others, such as [`crate::CommandLine`]'s compression
/// and count.
pub struct BatchLine;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FrameError {
    #[error("the line isn't a header, numbers and strings separated by `|`")]
    Separator,
    #[error("the header {0:?} isn't the minor, the compression and a count")]
    Header(String),
    #[error("the line is written with minor {minor}; this reader reads up to {newest}")]
    Minor { minor: u64, newest: u16 },
    #[error("the line isn't valid termbase text: {0}")]
    Encoding(String),
}

impl BatchLine {
    pub const PREFIX: &str = "\u{1b}]gb;";
    const SEPARATOR: char = '|';
    pub const SUFFIX: char = '\u{7}';

    /// A line of `values` without compression: the header is `minor`, 0 and the count.
    #[must_use]
    pub fn encode<T: Encode<Termbase>>(minor: u16, values: &[T]) -> String {
        let mut writer = TermbaseWriter::new();

        writer.set_minor(minor);

        for value in values {
            value
                .encode(&mut writer)
                .expect("every value of this minor encodes");
        }

        Self::write(
            minor,
            &[0, values.len() as u64],
            writer.values(),
            writer.buffer(),
        )
    }

    /// The values of a line without compression whose minor is at most `newest`.
    pub fn decode<T: Decode<Termbase>>(line: &str, newest: u16) -> Result<Vec<T>, FrameError> {
        let body = Self::strip(line).ok_or(FrameError::Separator)?;
        let (header, mut reader) = Self::open(body, newest)?;
        let [0, count] = header[..] else {
            return Err(FrameError::Header(Self::header(body).to_owned()));
        };
        let mut values = Vec::new();

        for _ in 0..count {
            values.push(
                T::decode(&mut reader).map_err(|error| FrameError::Encoding(error.to_string()))?,
            );
        }

        reader
            .verify_end()
            .map_err(|error| FrameError::Encoding(error.to_string()))?;

        Ok(values)
    }

    /// The line of `minor`, the numbers of `header` after it, and the already encoded `numbers` and `strings`.
    #[must_use]
    pub fn write(minor: u16, header: &[u64], numbers: &str, strings: &str) -> String {
        let mut line = String::with_capacity(numbers.len() + strings.len() + 16);

        line.push_str(Self::PREFIX);
        line.push_str(&minor.to_string());

        for number in header {
            line.push(',');
            line.push_str(&number.to_string());
        }

        line.push(Self::SEPARATOR);
        line.push_str(numbers);
        line.push(Self::SEPARATOR);
        line.push_str(strings);
        line.push(Self::SUFFIX);

        line
    }

    /// The header's numbers after the minor and a reader of the numbers and strings of `body`, a line without its
    /// prefix and suffix.
    pub fn open(body: &str, newest: u16) -> Result<(Vec<u64>, TermbaseReader<'_>), FrameError> {
        let (header, tail) = body
            .split_once(Self::SEPARATOR)
            .ok_or(FrameError::Separator)?;
        let (numbers, strings) = tail
            .split_once(Self::SEPARATOR)
            .ok_or(FrameError::Separator)?;
        let mut parts = header
            .split(',')
            .map(|value| {
                value
                    .bytes()
                    .all(|byte| byte.is_ascii_digit())
                    .then(|| value.parse().ok())
                    .flatten()
            })
            .collect::<Option<Vec<u64>>>()
            .filter(|parts| parts.len() > 1)
            .ok_or_else(|| FrameError::Header(header.to_owned()))?;
        let minor = parts.remove(0);

        if minor > u64::from(newest) {
            return Err(FrameError::Minor { minor, newest });
        }

        let reader = TermbaseReader::new(numbers, strings)
            .with_minor(u16::try_from(minor).unwrap_or(newest));

        Ok((parts, reader))
    }

    /// The line without its prefix and suffix; `None` for a line without them.
    #[must_use]
    pub fn strip(line: &str) -> Option<&str> {
        line.strip_prefix(Self::PREFIX)?.strip_suffix(Self::SUFFIX)
    }

    /// The header of `body`, a line without its prefix and suffix.
    #[must_use]
    pub fn header(body: &str) -> &str {
        body.split_once(Self::SEPARATOR)
            .map_or(body, |(header, _)| header)
    }
}
