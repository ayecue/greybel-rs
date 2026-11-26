use std::rc::Rc;

mod keyboard;
mod screen;
mod stdin;

pub use screen::TerminalScreen;
pub use stdin::TerminalStdin;

pub type TerminalStdout = greybel_io::BufferedStdout<TerminalScreen, Rc<dyn scheduler::Clock>>;
