use std::borrow::Cow;
use std::cell::Cell;
use std::future::Future;
use std::rc::Rc;

use duplex_core::{Channel, ChannelOptions, NextNotification};
use duplex_test_support::{Memory, MemoryQueue};
use greybel_io::{Output, PrintOptions};
use greybel_io_web::protocol::{OutputBatch, Program};
use greyhack_terminal_web::TerminalService;
use greyhack_terminal_web::protocol::{io, terminal};
use page::{Draw, LineLimits, Page, PageRouter, Redraw, Scene, SetLineLimits, Viewport};

pub mod page {
    duplex_core::include_protocol!("$PROTOCOLS/terminal", major = 1, role = client);
}

pub const VIEWPORT: Viewport = Viewport {
    width: 1000.0,
    height: 300.0,
    pixel_ratio: 2.0,
};

pub struct TerminalHarness {
    pub queue: MemoryQueue,
    pub page: Channel<Page, Memory>,
    pub program: Channel<Program, Memory>,
    pub redraws: Rc<Cell<usize>>,
    _terminal: (Channel<terminal::View, Memory>, Channel<io::Page, Memory>),
}

impl TerminalHarness {
    pub fn new() -> Self {
        let (page_transport, terminal_transport, queue) = Memory::create_transports();
        let view = Channel::new(&terminal_transport, ChannelOptions::default());
        let io_page = Channel::new(&terminal_transport, ChannelOptions::default());

        TerminalService::serve(&view, &io_page);

        let page = Channel::new(&page_transport, ChannelOptions::default());
        let program = Channel::new(&page_transport, ChannelOptions::default());
        let redraws = Rc::default();

        RedrawCounter(Rc::clone(&redraws)).attach(&page);
        queue.deliver();

        Self {
            queue,
            page,
            program,
            redraws,
            _terminal: (view, io_page),
        }
    }

    pub fn print(&self, text: &str) {
        let entries = [Output::Print {
            text: text.to_owned(),
            options: PrintOptions {
                new_line: true,
                replace: false,
            },
        }];

        self.program
            .send(&OutputBatch {
                entries: Cow::Borrowed(&entries),
                prints: None,
                replacement: None,
                work_microseconds: None,
            })
            .expect("sent");
        self.queue.deliver();
    }

    pub fn set_line_limits(&self, limits: Option<LineLimits>) {
        self.page.send(&SetLineLimits { limits }).expect("sent");
        self.queue.deliver();
    }

    pub fn draw(&self) -> Scene {
        let response_future = self.page.send(&Draw { viewport: VIEWPORT }).expect("sent");

        self.wait(response_future).expect("drawn")
    }

    pub fn wait<F: Future>(&self, future: F) -> F::Output {
        self.queue.drive(future)
    }
}

struct RedrawCounter(Rc<Cell<usize>>);

impl PageRouter for RedrawCounter {
    fn handle_redraw(&self, _message: Redraw, _next: NextNotification<Redraw>) {
        self.0.set(self.0.get() + 1);
    }
}
