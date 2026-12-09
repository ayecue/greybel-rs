use std::borrow::Cow;
use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

use duplex_core::{Channel, Driver, NextNotification};
use duplex_driver_web::PostMessageDriver;
use greybel_io::{CensorMode, GuiEvent, GuiEventReport, GuiHost, GuiInbox, GuiOp};

use crate::protocol::{self, ApplyGuiOps, GuiEventRef, Program, ProgramRouter, ReadGuiEvents};

pub struct PageGuiChannel<D: Driver = PostMessageDriver> {
    channel: Channel<Program, D>,
    inbox: Rc<RefCell<Rc<GuiInbox>>>,
}

impl<D: Driver> PageGuiChannel<D> {
    /// Call once per channel.
    #[must_use]
    pub fn new(channel: &Channel<Program, D>) -> Self {
        let inbox = Rc::new(RefCell::new(Rc::new(GuiInbox::default())));

        PageEventRouter {
            inbox: Rc::clone(&inbox),
            channel: channel.clone(),
        }
        .attach(channel);

        Self {
            channel: channel.clone(),
            inbox,
        }
    }

    #[must_use]
    pub fn start(&self) -> Rc<PageGui<D>> {
        let inbox = Rc::new(GuiInbox::default());
        let previous = self.inbox.replace(Rc::clone(&inbox));

        previous.close();

        Rc::new(PageGui {
            channel: self.channel.clone(),
            inbox,
        })
    }
}

pub struct PageGui<D: Driver = PostMessageDriver> {
    channel: Channel<Program, D>,
    inbox: Rc<GuiInbox>,
}

impl<D: Driver> GuiHost for PageGui<D> {
    fn apply(&self, ops: Vec<GuiOp>, censor: &[CensorMode]) {
        let _ = self.channel.send(&ApplyGuiOps {
            ops: Cow::Owned(ops),
            censor: (!censor.is_empty()).then_some(Cow::Borrowed(censor)),
        });
    }

    fn inbox(&self) -> Rc<GuiInbox> {
        Rc::clone(&self.inbox)
    }

    /// Completes after the page delivers events or the request fails.
    fn read_events(&self, count: u32) -> Pin<Box<dyn Future<Output = ()>>> {
        let response = self.channel.send(&ReadGuiEvents { count });

        Box::pin(async move {
            if let Ok(response) = response {
                let _ = response.await;
            }
        })
    }

    fn report(&self, report: GuiEventReport) {
        PageEventRouter::send_report(&self.channel, report);
    }
}

struct PageEventRouter<D: Driver> {
    inbox: Rc<RefCell<Rc<GuiInbox>>>,
    channel: Channel<Program, D>,
}

impl<D: Driver> PageEventRouter<D> {
    fn send_report(channel: &Channel<Program, D>, report: GuiEventReport) {
        let _ = channel.send(&protocol::GuiEventReport {
            window: report.window,
            id: report.id.map(Cow::Owned),
            kind: report.kind,
            values: report.values.map(Cow::Owned),
            drop: report.drop,
        });
    }
}

impl<D: Driver> ProgramRouter for PageEventRouter<D> {
    fn handle_gui_event(
        &self,
        message: GuiEventRef<'_>,
        _next: NextNotification<protocol::GuiEvent<'static>>,
    ) {
        let message = message.into_owned();
        let inbox = Rc::clone(&self.inbox.borrow());
        let event = GuiEvent {
            window: message.window,
            id: message.id.map(Cow::into_owned),
            kind: message.kind,
            values: message.values,
        };

        if let Err(drop) = inbox.try_push(event.clone()) {
            Self::send_report(&self.channel, GuiEventReport::create_drop(&event, drop));
        }
    }
}
