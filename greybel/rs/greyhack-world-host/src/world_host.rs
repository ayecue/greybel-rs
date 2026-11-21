//! A world with its connections, platform-neutral: each connection carries the `greyhack-world` protocol for programs
//! and the `greyhack-world-host` protocol, which describes and resets the world. A machine's world server accepts the
//! connections over loopback TCP; a world server in a web worker gets them from its web daemon.

use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::{Rc, Weak};

use duplex_core::{
    Channel, ChannelOptions, ConnectionEnd, Driver, ErrorCode, NextMessage, PendingConnection,
    Responder, Transport,
};
use greyhack_world_operations::WorldServer;
use scheduler::Scheduler;

use crate::protocol::{self, Host, HostInfo, HostRouter, Reset, ResetFailure};

/// A new world for a reset.
pub type WorldGeneration<'a> =
    Pin<Box<dyn Future<Output = Result<WorldServer, ResetFailure>> + 'a>>;

/// Where a world comes from: a reset gets a new one from it.
pub trait WorldSource {
    /// Generates the world again from its seed, replacing a saved one.
    fn regenerate(&self) -> WorldGeneration<'_>;

    /// Runs once the new world replaced the previous one, such as to remove the files of the previous one.
    fn finish_reset(&self) {}
}

/// The channels of a connection, which retain it: a reset closes its world channel.
struct ConnectionEntry {
    close_world: Box<dyn Fn()>,
    /// Whether both channels closed.
    is_closed: Box<dyn Fn() -> bool>,
}

/// A world, its connections, and resets of it.
pub struct WorldHost<S: Scheduler> {
    seed: String,
    scheduler: S,
    world: RefCell<WorldServer>,
    source: Box<dyn WorldSource>,
    channels: RefCell<Vec<ConnectionEntry>>,
    /// Connections whose transport is open.
    connections: Cell<usize>,
    /// Runs when a connection opens or ends.
    on_activity: Box<dyn Fn()>,
}

impl<S: Scheduler> WorldHost<S> {
    /// The world `world` of `seed` from `source`, running resets on `scheduler`; `on_activity` runs when a connection
    /// opens or ends.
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

    /// The current world, which a reset replaces.
    #[must_use]
    pub fn world(&self) -> WorldServer {
        self.world.borrow().clone()
    }

    /// Connections whose transport is open.
    #[must_use]
    pub fn connection_count(&self) -> usize {
        self.connections.get()
    }

    /// Attaches the world and host channels to `transport`. The connection ends after both channels close; if a peer
    /// opened only one, this happens when its transport disconnects.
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
        world.on_close(end.clone());
        admin.on_close(end);
        HostHandler(Rc::downgrade(self)).attach(&admin);
        self.channels
            .borrow_mut()
            .retain(|channel| !(channel.is_closed)());
        self.channels.borrow_mut().push(ConnectionEntry {
            close_world: Box::new({
                let world = world.clone();

                move || world.close(ErrorCode::ClosedChannel)
            }),
            is_closed: Box::new(move || {
                world.close_reason().is_some() && admin.close_reason().is_some()
            }),
        });
    }

    /// Regenerates the world from its source and closes all world channels, which interrupts their programs.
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

/// Handles the host messages of one connection.
struct HostHandler<S: Scheduler>(Weak<WorldHost<S>>);

impl<S: Scheduler> HostRouter for HostHandler<S> {
    fn on_connect(&self, (): (), connection: PendingConnection<protocol::WorldHost>) {
        if let Some(host) = self.0.upgrade() {
            connection.accept(HostInfo {
                seed: host.seed.clone(),
            });
        }
    }

    fn on_reset(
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
