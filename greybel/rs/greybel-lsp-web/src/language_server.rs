use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use duplex_core::{Channel, Driver, ErrorCode, NextNotification};
use duplex_driver_web::EventLoop;
use greybel_lsp::types::ErrorCodes;
use greybel_lsp::{Message, Response, ResponseError, Server as LspServer};

use crate::protocol::{ClientMessage, ClientMessageRef, Server, ServerMessage, ServerRouter};

/// Processes one queued message per event-loop turn so cancellations can arrive between messages.
pub(crate) struct LanguageServer<D: Driver> {
    channel: Channel<Server, D>,
    server: Rc<RefCell<LspServer>>,
    is_queue_active: Rc<Cell<bool>>,
}

impl<D: Driver + 'static> LanguageServer<D> {
    pub(crate) fn serve(channel: &Channel<Server, D>) {
        Self {
            channel: channel.clone(),
            server: Rc::new(RefCell::new(LspServer::new())),
            is_queue_active: Rc::new(Cell::new(false)),
        }
        .attach(channel);
    }

    fn push(&self, json: &str) {
        match serde_json::from_str::<Message>(json) {
            Ok(message) => self.server.borrow_mut().push(message),
            Err(error) => Self::send(
                &self.channel,
                &Message::Response(Response::from_error(
                    None,
                    ResponseError::new(ErrorCodes::InvalidRequest, error.to_string()),
                )),
            ),
        }
    }

    fn process_queue(&self) {
        if self.is_queue_active.replace(true) {
            return;
        }

        let channel = self.channel.clone();
        let server = Rc::clone(&self.server);
        let is_queue_active = Rc::clone(&self.is_queue_active);

        wasm_bindgen_futures::spawn_local(async move {
            loop {
                EventLoop::yield_now().await;

                if !server.borrow().has_queued_messages() {
                    break;
                }

                let output = server.borrow_mut().process();

                for message in &output {
                    Self::send(&channel, message);
                }

                if server.borrow().exit_code().is_some() {
                    channel.close(ErrorCode::ClosedChannel);

                    break;
                }
            }

            is_queue_active.set(false);
        });
    }

    fn send(channel: &Channel<Server, D>, message: &Message) {
        let json = serde_json::to_string(message).expect("a message is plain JSON");
        let _ = channel.send(&ServerMessage {
            json: Cow::Owned(json),
        });
    }
}

impl<D: Driver + 'static> ServerRouter for LanguageServer<D> {
    fn handle_client_message(
        &self,
        message: ClientMessageRef<'_>,
        _next: NextNotification<ClientMessage<'static>>,
    ) {
        self.push(message.json);
        self.process_queue();
    }
}
