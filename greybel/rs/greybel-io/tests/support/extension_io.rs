use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use greybel_io::{InputFuture, Io, NullIo, TerminalExtension};
use greybel_terminal_extension::{Command, CommandLine, Response, TerminalSize};

use super::stdout_buffer::ManualClock;

/// The simulator's terminal extension as a program reaches it: through `user_input` prompts and `poll_input`.
pub struct ExtensionIo;

impl ExtensionIo {
    pub fn create() -> Io {
        TerminalExtension::attach(
            Io {
                stdout: Rc::new(NullIo),
                stdin: Rc::new(NullIo),
            },
            TerminalSize::new(1000, 600),
            Rc::new(ManualClock::default()),
        )
    }

    /// The response the terminal gives a `user_input` prompt that sends `commands` as its request.
    pub fn send_request(io: &Io, commands: &[Command]) -> Option<String> {
        io.stdin.respond_to_prompt(&CommandLine::write_prompt(
            &CommandLine::write_commands(commands),
            "Press any key",
        ))
    }

    pub fn read_response(line: &str) -> Response {
        CommandLine::read_response(line)
            .expect("a response line")
            .expect("a valid response")
    }

    /// What `poll_input` reads while the terminal writes snapshots, or `None` before `Hello`.
    pub fn read_input(io: &Io) -> Option<String> {
        io.stdin.read_snapshot().map(Self::resolve)
    }

    pub fn resolve<T>(mut future: InputFuture<T>) -> T {
        let mut context = Context::from_waker(Waker::noop());

        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => value.expect("an input"),
            Poll::Pending => panic!("the test input is ready at once"),
        }
    }
}
