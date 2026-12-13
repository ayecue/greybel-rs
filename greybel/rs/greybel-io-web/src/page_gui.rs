use std::borrow::Cow;
use std::rc::Rc;

use duplex_core::{Channel, Driver};
use duplex_scheduler::Scheduler as _;
use greybel_io::{GuiEventReport, GuiHost, GuiInbox};

use crate::protocol::{self, ApplyGuiOps, GuiEvent, Page, ReadGuiEvents};

pub struct PageGuiServer {
    inbox: Rc<GuiInbox>,
}

impl PageGuiServer {
    #[must_use]
    pub fn serve<D: Driver>(channel: &Channel<Page, D>, host: Rc<dyn GuiHost>) -> Self {
        let inbox = host.inbox();

        channel.handle({
            let host = Rc::clone(&host);
            let inbox = Rc::clone(&inbox);
            let channel = channel.clone();

            move |request: ReadGuiEvents, response, _next| {
                let read = host.read_events(request.count);
                let inbox = Rc::clone(&inbox);
                let channel = channel.clone();

                channel
                    .driver()
                    .scheduler()
                    .clone()
                    .spawn(Box::pin(async move {
                        read.await;

                        // Deliver events before the response.
                        while let Some(event) = inbox.try_next() {
                            Self::send(&channel, event);
                        }

                        response.respond(true);
                    }));
            }
        });
        channel.subscribe::<protocol::GuiEventReport<'static>>({
            let host = Rc::clone(&host);

            move |message, _next| {
                let message = message.into_owned();

                host.report(GuiEventReport {
                    window: message.window,
                    id: message.id.map(Cow::into_owned),
                    kind: message.kind,
                    values: message.values.map(Cow::into_owned),
                    drop: message.drop,
                });
            }
        });
        channel.subscribe::<ApplyGuiOps>(move |message, _next| {
            let message = message.into_owned();
            let censor = message.censor.map(Cow::into_owned).unwrap_or_default();

            host.apply(message.ops.into_owned(), &censor);
        });

        let server = Self {
            inbox: Rc::clone(&inbox),
        };
        let channel = channel.clone();

        channel
            .driver()
            .scheduler()
            .clone()
            .spawn(Box::pin(async move {
                while let Some(event) = inbox.next().await {
                    Self::send(&channel, event);
                }
            }));

        server
    }

    fn send<D: Driver>(channel: &Channel<Page, D>, event: greybel_io::GuiEvent) {
        let _ = channel.send(&GuiEvent {
            window: event.window,
            id: event.id.map(Cow::Owned),
            kind: event.kind,
            values: event.values,
        });
    }
}

impl Drop for PageGuiServer {
    fn drop(&mut self) {
        self.inbox.close();
    }
}
