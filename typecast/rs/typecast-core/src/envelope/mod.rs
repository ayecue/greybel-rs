pub(crate) mod error;

use crate::StreamError;

/// Where a record lies at the start of a byte stream: its bytes at `start..end`, and the stream continues at `next`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordSpan {
    pub start: usize,
    pub end: usize,
    pub next: usize,
}

/// How a codec frames each record of a byte stream: a header before it and a footer after it, such as the length
/// of a binary record or the newline after a JSON record.
pub trait Envelope {
    /// The bytes written before a record.
    type Header: AsRef<[u8]>;

    /// The most bytes [`Self::create_header`] writes.
    const MAX_HEADER_BYTES: usize;
    /// The longest record a header of at most [`Self::MAX_HEADER_BYTES`] frames.
    const MAX_RECORD_BYTES: usize;
    /// The bytes written after a record.
    const FOOTER: &'static [u8];

    fn create_header(length: usize) -> Self::Header;

    /// The record at the start of `bytes`, or `None` while it is incomplete.
    ///
    /// # Errors
    ///
    /// Returns an error for a record longer than `max_length` or a malformed header.
    fn find_record(bytes: &[u8], max_length: usize) -> Result<Option<RecordSpan>, StreamError>;

    /// The bytes the incomplete record at the start of `bytes` takes with its envelope, when the header tells it
    /// before the record is complete.
    fn resolve_record_size(bytes: &[u8]) -> Option<usize>;
}
