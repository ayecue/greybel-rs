mod types;

pub use types::{Breakpoint, DebugEntry, DebugFrame, DebugValue, StackItem};

/// Debugger step mode stored in `ContextStepRpc.mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepMode {
    /// Stops at the next line regardless of function.
    Into = 0,
    /// Stops at the next line in the current function, or its caller after return.
    Over = 1,
    /// Stops at the next line after control returns to the caller.
    Out = 2,
}
