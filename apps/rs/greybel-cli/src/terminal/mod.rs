//! Process terminal hosting, game-style output, and interactive debugging.

mod debugger;
mod host;
mod line;
mod screen;

pub use debugger::Debugger;
pub use host::{TerminalRuntime, TerminalSetup};
pub use line::TerminalLine;
pub use screen::RichTextScreen;
