/// A byte stream whose records aren't framed correctly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StreamError {
    #[error("a record of {length} bytes is longer than {maximum}")]
    RecordSize { length: usize, maximum: usize },
    #[error("a record's header takes more than {maximum} bytes")]
    HeaderSize { maximum: usize },
    #[error("the bytes end inside a record")]
    Incomplete,
}
