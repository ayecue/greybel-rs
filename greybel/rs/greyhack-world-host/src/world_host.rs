use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::{Rc, Weak};

use duplex_core::{
    Channel, ChannelOptions, ConnectionEnd, Driver, ErrorCode, NextMessage, PendingConnection,
    Responder, Transport,
};
use duplex_scheduler::Scheduler;
use greyhack_world_operations::WorldServer;

use crate::protocol::{self, Host, HostInfo, HostRouter, Reset, ResetFailure};

pub type WorldGeneration<'a> =
    Pin<Box<dyn Future<Output = Result<WorldServer, ResetFailure>> + 'a>>;

pub trait WorldSource {
    fn regenerate(&self) -> WorldGeneration<'_>;

    fn finish_reset(&self) {}
}

struct ConnectionEntry {
    close_world: Box<dyn Fn()>,
    is_inactive: Box<dyn Fn() -> bool>,
}

pub struct WorldHost<S: Scheduler> {
    seed: String,
    scheduler: S,
    world: RefCell<WorldServer>,
    source: Box<dyn WorldSource>,
    channels: RefCell<Vec<ConnectionEntry>>,
    connections: Cell<usize>,
    on_activity: Box<dyn Fn()>,
}

impl<S: Scheduler> WorldHost<S> {
    #[must_use]
    pub fn new(
        seed: impl Into<String>,
        world: WorldServer,
        source: Box<dyn WorldSource>,
        scheduler: S,
        on_activity: Box<dyn Fn()>,
    ) -> Rc<Self> {
        Rc::new(Self {
            seed: seed.into(),
            scheduler,
            world: RefCell::new(world),
            source,
            channels: RefCell::default(),
            connections: Cell::new(0),
            on_activity,
        })
    }

    #[must_use]
    pub fn seed(&self) -> &str {
        &self.seed
    }

    #[must_use]
    pub fn world(&self) -> WorldServer {
        self.world.borrow().clone()
    }

    #[must_use]
    pub fn connection_count(&self) -> usize {
        self.connections.get()
    }

    pub fn attach<D: Driver>(self: &Rc<Self>, transport: &Transport<D>) {
        let closes = Rc::new(Cell::new(0));
        let end = {
            let host = Rc::downgrade(self);

            move |_: &ConnectionEnd| {
                closes.set(closes.get() + 1);

                if closes.get() == 2
                    && let Some(host) = host.upgrade()
                {
                    host.connections.set(host.connections.get() - 1);
                    (host.on_activity)();
                }
            }
        };
        let world = self.world.borrow().attach(transport);
        let admin = Channel::<Host, _>::new(transport, ChannelOptions::default());

        self.connections.set(self.connections.get() + 1);
        (self.on_activity)();
        world.subscribe_close(end.clone());
        admin.subscribe_close(end);
        HostHandler(Rc::downgrade(self)).attach(&admin);
        self.channels
            .borrow_mut()
            .retain(|channel| !(channel.is_inactive)());
        self.channels.borrow_mut().push(ConnectionEntry {
            close_world: Box::new({
                let world = world.clone();

                move || world.close(ErrorCode::ClosedChannel)
            }),
            is_inactive: Box::new(move || {
                world.close_reason().is_some() && admin.close_reason().is_some()
            }),
        });
    }

    async fn reset(&self) -> Result<HostInfo, ResetFailure> {
        let world = self.source.regenerate().await?;
        let previous = std::mem::replace(&mut *self.world.borrow_mut(), world);

        for channel in self.channels.borrow().iter() {
            (channel.close_world)();
        }

        drop(previous);
        self.source.finish_reset();

        Ok(HostInfo {
            seed: self.seed.clone(),
        })
    }
}

struct HostHandler<S: Scheduler>(Weak<WorldHost<S>>);

impl<S: Scheduler> HostRouter for HostHandler<S> {
    fn handle_connect(&self, (): (), connection: PendingConnection<protocol::WorldHost>) {
        if let Some(host) = self.0.upgrade() {
            connection.accept(HostInfo {
                seed: host.seed.clone(),
            });
        }
    }

    fn handle_reset(
        &self,
        _message: Reset,
        responder: Responder<HostInfo, ResetFailure>,
        _next: NextMessage<Reset>,
    ) {
        let Some(host) = self.0.upgrade() else {
            return;
        };

        host.scheduler.clone().spawn(Box::pin(async move {
            match host.reset().await {
                Ok(info) => responder.respond(info),
                Err(failure) => responder.fail(failure),
            }
        }));
    }
}
