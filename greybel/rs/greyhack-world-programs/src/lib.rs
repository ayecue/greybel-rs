#![deny(clippy::await_holding_refcell_ref)]

mod error;
mod object;
mod program;
mod state;
mod trees;

pub mod protocol;

pub use error::{RouteError, RouteResult};
pub use object::{
    Handle, ObjectClass, ObjectIdentity, ObjectReach, ObjectTable, ObjectTableHandle,
};
pub use program::{
    ClientProgramEnd, Process, Program, ProgramEnd, ProgramKind, ProgramTree,
    RouteEffect as RouteEffects, Stage, TerminalClose, TerminalInfo, TerminalStack,
};
pub use state::StateMap;
pub use trees::{ProgramTreePool, TreeId};
