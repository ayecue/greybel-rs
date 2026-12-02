use std::rc::Rc;

use greybel_io::{Io, NullIo, PrintOptions, TerminalExtension};
use greybel_terminal_extension::{Area, Command, CommandLine, Response, TerminalSize};

#[test]
fn should_report_the_text_size_left_by_the_region() {
    let io = TerminalExtension::attach(
        Io {
            stdout: Rc::new(NullIo),
            stdin: Rc::new(NullIo),
        },
        TerminalSize::new(1000, 600),
    );

    io.stdout.print(
        &CommandLine::write_commands(&[
            Command::Palette {
                colors: vec![0xffff_ffff],
            },
            Command::Canvas {
                canvas: 1,
                area: Area {
                    x: 0,
                    y: 0,
                    width: 256,
                    height: 128,
                },
                scale: 2 * Command::SCALE_UNIT,
            },
            Command::Fill {
                canvas: 1,
                area: Area {
                    x: 0,
                    y: 0,
                    width: 256,
                    height: 128,
                },
                color: 0,
            },
            Command::Present { canvas: 1 },
            Command::Size { request: 1 },
            Command::TextSize { request: 2 },
        ]),
        PrintOptions::default(),
    );

    assert_eq!(
        io.stdin.take_response(),
        Some(CommandLine::write_response(&Response::Size {
            request: 1,
            width: 1000,
            height: 600,
        }))
    );
    assert_eq!(
        io.stdin.take_response(),
        Some(CommandLine::write_response(&Response::Size {
            request: 2,
            width: 1000,
            height: 344,
        }))
    );
}
