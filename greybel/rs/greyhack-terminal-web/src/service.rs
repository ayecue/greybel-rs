use std::cell::RefCell;
use std::rc::Rc;

use duplex_core::{Channel, Driver, NextMessage, NextNotification, Responder};
use greybel_io::OutputRef;
use text_mesh_core::LineSplitRule;

use crate::protocol::io::{self, OutputBatch, OutputBatchRef, PageRouter};
use crate::protocol::terminal::{
    Draw, Image, Paint, Redraw, Scene, ScreenText, Scroll, SetLineLimits, TextureFailure,
    TextureSet, Textures, View, ViewRouter,
};
use crate::terminal::Terminal;

pub struct TerminalService<D: Driver> {
    terminal: RefCell<Terminal>,
    view: Channel<View, D>,
}

impl<D: Driver> TerminalService<D> {
    pub fn serve(view: &Channel<View, D>, page: &Channel<io::Page, D>) {
        let service = Rc::new(Self {
            terminal: RefCell::new(Terminal::new()),
            view: view.clone(),
        });

        ViewHandler(Rc::clone(&service)).attach(view);
        PageHandler(service).attach(page);
    }
}

struct ViewHandler<D: Driver>(Rc<TerminalService<D>>);

impl<D: Driver> ViewRouter for ViewHandler<D> {
    fn handle_textures(
        &self,
        _message: Textures,
        responder: Responder<TextureSet, TextureFailure>,
        _next: NextMessage<Textures>,
    ) {
        match Terminal::load_textures() {
            Ok(textures) => responder.respond(textures),
            Err(failure) => responder.fail(failure),
        }
    }

    fn handle_draw(&self, message: Draw, responder: Responder<Scene>, _next: NextMessage<Draw>) {
        responder.respond(self.0.terminal.borrow_mut().draw(&message.viewport));
    }

    fn handle_paint(&self, message: Paint, responder: Responder<Image>, _next: NextMessage<Paint>) {
        responder.respond(self.0.terminal.borrow_mut().paint(&message.viewport));
    }

    fn handle_scroll(&self, message: Scroll, _next: NextNotification<Scroll>) {
        self.0.terminal.borrow_mut().scroll_by(message.delta);
    }

    fn handle_set_line_limits(
        &self,
        message: SetLineLimits,
        _next: NextNotification<SetLineLimits>,
    ) {
        let split_rule = message
            .limits
            .map_or(LineSplitRule::Game, |limits| limits.split_rule());

        self.0.terminal.borrow_mut().set_split_rule(split_rule);

        let _ = self.0.view.send(&Redraw {});
    }
}

struct PageHandler<D: Driver>(Rc<TerminalService<D>>);

impl<D: Driver> PageRouter for PageHandler<D> {
    fn handle_output_batch(
        &self,
        message: OutputBatchRef<'_>,
        _next: NextNotification<OutputBatch>,
    ) {
        let output: Vec<_> = message
            .entries
            .into_iter()
            .map(OutputRef::into_owned)
            .collect();

        let text = self.0.terminal.borrow_mut().show(&output);

        let _ = self.0.view.send(&Redraw {});
        let _ = self.0.view.send(&ScreenText { text: text.into() });
    }
}
