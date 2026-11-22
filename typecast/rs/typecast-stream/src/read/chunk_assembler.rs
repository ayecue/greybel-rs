/// What a chunk added to a [`ChunkAssembler`] completes.
#[derive(Debug, PartialEq, Eq)]
pub enum ChunkOutcome {
    /// The record has more chunks.
    Incomplete,
    Complete(Vec<u8>),
    /// The record was refused or outgrew its limit; its chunks are dropped up to its last one.
    Refusal,
}

/// Joins the chunks of a record split for transmission: chunks are added in order, the last one flagged.
#[derive(Debug, Default)]
pub struct ChunkAssembler {
    bytes: Vec<u8>,
    limit: Option<usize>,
    refuses: bool,
}

impl ChunkAssembler {
    /// Adds `chunk`, the record's last when `ends`. `limit` reads the first chunk of each record and returns the most
    /// bytes the record may take, or `None` to refuse it.
    pub fn add(
        &mut self,
        chunk: &[u8],
        ends: bool,
        limit: impl FnOnce(&[u8]) -> Option<usize>,
    ) -> ChunkOutcome {
        if self.limit.is_none() && !self.refuses {
            self.limit = limit(chunk);
            self.refuses = self.limit.is_none();
        }

        let fits = self
            .limit
            .is_some_and(|limit| self.bytes.len() + chunk.len() <= limit);

        if self.refuses || !fits {
            self.bytes.clear();
            self.limit = None;
            self.refuses = !ends;

            return ChunkOutcome::Refusal;
        }

        self.bytes.extend_from_slice(chunk);
        if !ends {
            return ChunkOutcome::Incomplete;
        }

        self.limit = None;

        ChunkOutcome::Complete(std::mem::take(&mut self.bytes))
    }

    /// Drops the chunks of the current record.
    pub fn clear(&mut self) {
        self.bytes.clear();
        self.limit = None;
        self.refuses = false;
    }
}
