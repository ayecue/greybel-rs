use std::cell::RefCell;
use std::future::{Future, poll_fn};
use std::task::Poll;

use duplex_core::{Driver, Port, Role, Transport};
use futures_util::future::{AbortHandle, Abortable};
use scheduler::Scheduler as _;

use crate::protocol::server::{ChannelRole, RelayChannel};

/// Relays channels of a task's program to the connection that controls the task, without their protocols.
///
/// For each channel, a relay on the program's transport takes the controller's role and one on the controller's
/// transport the program's role; the daemon joins their ports. Releasing the controller drops the ports, so both
/// relays close their connections: the program's channel listens or opens again for the next controller.
pub(super) struct ChannelBridge<D: Driver> {
    program: Transport<D>,
    channels: Vec<(u32, Role)>,
    /// Port joins of the current controller's relays; aborting them drops the ports.
    joins: RefCell<Vec<AbortHandle>>,
}

impl<D: Driver> ChannelBridge<D> {
    pub(super) fn new(program: Transport<D>, relays: &[RelayChannel]) -> Self {
        Self {
            program,
            channels: relays
                .iter()
                .map(|relay| (relay.channel, Self::role(relay.program_role)))
                .collect(),
            joins: RefCell::new(Vec::new()),
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.channels.is_empty()
    }

    /// Relays the channels to `controller`, releasing the previous controller first and waiting until its relays
    /// close on the program's transport.
    pub(super) async fn attach(&self, controller: &Transport<D>, scheduler: &D::Scheduler) {
        self.release();

        for &(channel, program_role) in &self.channels {
            while self
                .program
                .has_channel(channel, Self::opposite_role(program_role))
            {
                Self::yield_now().await;
            }
        }

        let mut joins = Vec::with_capacity(self.channels.len());

        for &(channel, program_role) in &self.channels {
            let controller_role = Self::opposite_role(program_role);
            let mut program_port = None;
            let mut controller_port = None;
            let program_relay =
                self.program
                    .spawn_channel(channel, controller_role, program_role, |port| {
                        program_port = Some(port);
                    });
            let controller_relay =
                controller.spawn_channel(channel, program_role, controller_role, |port| {
                    controller_port = Some(port);
                });
            let (handle, registration) = AbortHandle::new_pair();

            scheduler.spawn(Box::pin(program_relay));
            scheduler.spawn(Box::pin(controller_relay));
            scheduler.spawn(Box::pin(async move {
                let _ = Abortable::new(
                    Self::join(
                        program_port.expect("the program relay passes its port"),
                        controller_port.expect("the controller relay passes its port"),
                    ),
                    registration,
                )
                .await;
            }));
            joins.push(handle);
        }

        *self.joins.borrow_mut() = joins;
    }

    /// Ends the relays to the current controller, if any.
    pub(super) fn release(&self) {
        for join in self.joins.borrow_mut().drain(..) {
            join.abort();
        }
    }

    /// Forwards the batches of each port to the other until either closes or the future is dropped; dropping it
    /// drops both ports.
    async fn join(first: Port, second: Port) {
        let (first_sender, mut first_receiver) = first.split();
        let (second_sender, mut second_receiver) = second.split();
        let forward = Box::pin(async move {
            while let Some(batch) = first_receiver.receive().await {
                if !second_sender.send(&batch) {
                    break;
                }
            }
        });
        let backward = Box::pin(async move {
            while let Some(batch) = second_receiver.receive().await {
                if !first_sender.send(&batch) {
                    break;
                }
            }
        });

        futures_util::future::select(forward, backward).await;
    }

    /// Lets other tasks run before the caller continues.
    fn yield_now() -> impl Future<Output = ()> {
        let mut is_yielded = false;

        poll_fn(move |context| {
            if is_yielded {
                return Poll::Ready(());
            }

            is_yielded = true;
            context.waker().wake_by_ref();

            Poll::Pending
        })
    }

    pub(super) const fn role(role: ChannelRole) -> Role {
        match role {
            ChannelRole::Client => Role::Client,
            ChannelRole::Provider => Role::Provider,
        }
    }

    const fn opposite_role(role: Role) -> Role {
        match role {
            Role::Client => Role::Provider,
            Role::Provider => Role::Client,
        }
    }
}
