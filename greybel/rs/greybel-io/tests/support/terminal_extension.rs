use std::rc::Rc;

use greybel_io::{Io, NullIo, TerminalExtension};
use greybel_terminal_extension::{CommandLine, Response, TerminalSize};

pub fn create_io() -> Io {
    TerminalExtension::attach(
        Io {
            stdout: Rc::new(NullIo),
            stdin: Rc::new(NullIo),
        },
        TerminalSize::new(1000, 600),
    )
}

/// The snapshot's number, presses, press offset and pressed keys.
pub fn read_snapshot(line: &str) -> (u32, Vec<String>, u32, Vec<String>) {
    match CommandLine::read_response(line) {
        Some(Ok(Response::Snapshot {
            number,
            presses,
            press_offset,
            pressed_keys,
            ..
        })) => (number, presses, press_offset, pressed_keys),
        _ => panic!("no snapshot: {line:?}"),
    }
}
