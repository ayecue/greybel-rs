use std::fmt;
use std::marker::PhantomData;
use std::rc::Rc;

use typecast_core::{Envelope, StreamError};

use crate::{BufferPool, OutboundRecord, Record};

const FIRST_READ_BYTES: usize = 4 * 1024;
const MAX_READ_BYTES: usize = 64 * 1024;

/// Reads the records of a byte stream that `S` frames, from reads of any size: each complete record as a range of a
/// shared read buffer, retaining an incomplete record until its remainder is read. Reads grow from 4 KiB to 64 KiB.
pub struct RecordStream<S: Envelope> {
    buffer: Rc<[u8]>,
    start: usize,
    end: usize,
    read_size: usize,
    read_max_size: usize,
    max_record_bytes: usize,
    buffers: BufferPool,
    envelope: PhantomData<S>,
}

impl<S: Envelope> Default for RecordStream<S> {
    fn default() -> Self {
        Self {
            buffer: Rc::from([]),
            start: 0,
            end: 0,
            read_size: FIRST_READ_BYTES,
            read_max_size: 0,
            max_record_bytes: Self::DEFAULT_MAX_RECORD_BYTES,
            buffers: BufferPool::default(),
            envelope: PhantomData,
        }
    }
}

impl<S: Envelope> fmt::Debug for RecordStream<S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RecordStream")
            .field("unread", &(self.end - self.start))
            .finish_non_exhaustive()
    }
}

impl<S: Envelope> RecordStream<S> {
    /// The longest record a stream reads unless [`Self::with_max_record_bytes`] says otherwise.
    pub const DEFAULT_MAX_RECORD_BYTES: usize = 64 * 1024 * 1024;
    /// The most bytes an envelope's header takes.
    pub const RESERVED_HEADER_BYTES: usize = S::MAX_HEADER_BYTES;

    /// Records longer than `max_record_bytes` fail, 64 MiB by default, and at most the envelope's
    /// [`Envelope::MAX_RECORD_BYTES`].
    #[must_use]
    pub fn with_max_record_bytes(mut self, max_record_bytes: usize) -> Self {
        self.max_record_bytes = max_record_bytes.min(S::MAX_RECORD_BYTES);

        self
    }

    /// Adds the envelope's header and footer around `record`.
    pub fn enclose(record: &mut OutboundRecord) {
        record.prepend(S::create_header(record.len()).as_ref());
        record.append(S::FOOTER);
    }

    /// The buffer tail for the next stream read; pass the count of bytes read into it to [`Self::read`].
    pub fn take_remains(&mut self) -> &mut [u8] {
        let size = self.read_size.max(self.resolve_incomplete_size());
        let fits = self.start + size <= self.buffer.len() && self.end < self.buffer.len();

        if !fits || Rc::get_mut(&mut self.buffer).is_none() {
            self.relocate(size);
        }

        let end = self.end;
        let read_target = &mut Rc::get_mut(&mut self.buffer)
            .expect("the stream reads into a buffer of its own")[end..];

        self.read_max_size = read_target.len();

        read_target
    }

    /// Consumes `count` bytes read into [`Self::take_remains`] and calls `receive` for each complete record.
    ///
    /// # Errors
    ///
    /// Returns an error for a record that is too long or badly framed, then resets the stream.
    pub fn read(
        &mut self,
        count: usize,
        mut receive: impl FnMut(Record),
    ) -> Result<(), StreamError> {
        self.end += count;
        if count >= self.read_max_size && self.read_size < MAX_READ_BYTES {
            self.read_size *= 2;
        }

        loop {
            let unread = &self.buffer[self.start..self.end];
            let span = S::find_record(unread, self.max_record_bytes).and_then(|span| {
                if span.is_none()
                    && unread.len() > self.max_record_bytes.saturating_add(S::MAX_HEADER_BYTES)
                {
                    return Err(StreamError::RecordSize {
                        length: unread.len(),
                        maximum: self.max_record_bytes,
                    });
                }

                Ok(span)
            });
            let span = match span {
                Ok(Some(span)) => span,
                Ok(None) => return Ok(()),
                Err(error) => {
                    self.start = 0;
                    self.end = 0;

                    return Err(error);
                }
            };

            receive(Record::new(
                Rc::clone(&self.buffer),
                self.start + span.start..self.start + span.end,
            ));
            self.start += span.next;
        }
    }

    /// Calls `receive` for each complete record of `bytes`, retaining an incomplete trailing record.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Self::read`].
    pub fn process(
        &mut self,
        mut bytes: &[u8],
        mut receive: impl FnMut(Record),
    ) -> Result<(), StreamError> {
        while !bytes.is_empty() {
            let read_target = self.take_remains();
            let count = read_target.len().min(bytes.len());

            read_target[..count].copy_from_slice(&bytes[..count]);
            bytes = &bytes[count..];
            self.read(count, &mut receive)?;
        }

        Ok(())
    }

    /// Calls `receive` for each record of `record`, which contains complete framed records.
    ///
    /// # Errors
    ///
    /// Returns an error for a record that is too long, badly framed, or incomplete.
    pub fn split(
        record: &Record,
        max_record_bytes: usize,
        mut receive: impl FnMut(Record),
    ) -> Result<(), StreamError> {
        let range = record.range();
        let bytes = record.as_slice();
        let mut at = 0;

        while at < bytes.len() {
            let Some(span) = S::find_record(&bytes[at..], max_record_bytes)? else {
                return Err(StreamError::Incomplete);
            };
            let start = range.start + at;

            receive(Record::new(
                Rc::clone(record.buffer()),
                start + span.start..start + span.end,
            ));
            at += span.next;
        }

        Ok(())
    }

    fn resolve_incomplete_size(&self) -> usize {
        S::resolve_record_size(&self.buffer[self.start..self.end]).unwrap_or(0)
    }

    /// Moves the unread bytes to the start of an unshared buffer of at least `size` bytes: the current buffer when
    /// possible, else a retained or a new one.
    fn relocate(&mut self, size: usize) {
        let unread = self.end - self.start;
        let size = size.max(unread + 1);

        if self.buffer.len() >= size
            && let Some(buffer) = Rc::get_mut(&mut self.buffer)
        {
            buffer.copy_within(self.start..self.end, 0);
        } else {
            let mut fresh = self.buffers.recycle_by_size(size);

            Rc::get_mut(&mut fresh).expect("a buffer nothing else references")[..unread]
                .copy_from_slice(&self.buffer[self.start..self.end]);

            let old = std::mem::replace(&mut self.buffer, fresh);

            self.buffers.retain(old);
        }

        self.start = 0;
        self.end = unread;
    }
}
