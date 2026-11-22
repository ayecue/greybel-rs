//! Records of byte streams, for any typecast codec: reading the records a [`typecast_core::Envelope`] frames from
//! reads of any size, the shared buffers they are read into, outbound records with room for their envelope header, and
//! joining the chunks of a record split for transmission.

mod read;
mod write;

pub use read::buffer_pool::BufferPool;
pub use read::chunk_assembler::{ChunkAssembler, ChunkOutcome};
pub use read::record::Record;
pub use read::record_stream::RecordStream;
pub use write::outbound::{OutboundPool, OutboundRecord};
