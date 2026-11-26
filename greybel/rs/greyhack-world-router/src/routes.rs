use duplex_core::{Exchange, Message};
use greyhack_world_programs::protocol::ScriptFailure;

pub type OperationResponse<R> = duplex_core::ValueResponse<R, ScriptFailure>;
pub type ResponderOf<M> = <<M as Message>::Exchange as Exchange>::Responder;
