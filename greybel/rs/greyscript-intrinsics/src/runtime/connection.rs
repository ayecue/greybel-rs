use std::cell::Cell;
use std::future::Future;
use std::rc::Rc;
use std::time::Duration;

use duplex_core::{Channel, Driver, ErrorCode};
use greybel_interpreter::Stdout;
use greyhack_behaviour::META_MAIL_COOLDOWN;
use tokio::sync::Notify;

use super::handle::{Handle, HandleTable};
use super::programs::ProgramTable;
use crate::protocol::{
    ObjectId, Program, ProgramChannel, ProgramId, ProgramRouter, ReleaseObjects,
};

#[derive(Clone)]
pub struct ServerConnection {
    channel: Rc<dyn ProgramChannel>,
    programs: Rc<ProgramTable>,
    handles: Rc<HandleTable>,
    last_mail_at: Rc<Cell<Option<Duration>>>,
    disconnect_handler: Rc<DisconnectHandler>,
    closer: Rc<dyn Fn()>,
}

#[derive(Default)]
struct DisconnectHandler {
    close_status: Cell<bool>,
    notify: Notify,
}

impl ServerConnection {
    #[must_use]
    pub fn new<D: Driver>(channel: Channel<Program, D>) -> Self {
        let programs = Rc::new(ProgramTable::default());

        let disconnect_handler = Rc::new(DisconnectHandler::default());
        let transport = channel.transport().clone();

        Rc::clone(&programs).attach(&channel);
        channel.subscribe_close({
            let disconnect_handler = Rc::clone(&disconnect_handler);

            move |_| {
                disconnect_handler.close_status.set(true);
                disconnect_handler.notify.notify_waiters();
            }
        });

        Self {
            channel: Rc::new(channel),
            programs,
            handles: Rc::default(),
            last_mail_at: Rc::default(),
            disconnect_handler,
            closer: Rc::new(move || transport.close_all(ErrorCode::ClosedChannel)),
        }
    }

    pub fn close(&self) {
        (self.closer)();
    }

    pub fn wait_for_disconnect(&self) -> impl Future<Output = ()> + 'static {
        let disconnect_handler = Rc::clone(&self.disconnect_handler);

        async move {
            let notification = disconnect_handler.notify.notified();
            let mut notification = std::pin::pin!(notification);

            notification.as_mut().enable();

            if !disconnect_handler.close_status.get() {
                notification.await;
            }
        }
    }

    #[must_use]
    pub fn use_mail_cooldown(&self, now: Duration) -> bool {
        if self
            .last_mail_at
            .get()
            .is_some_and(|previous| now.saturating_sub(previous) < META_MAIL_COOLDOWN)
        {
            return false;
        }

        self.last_mail_at.set(Some(now));

        true
    }

    #[must_use]
    pub fn channel(&self) -> &Rc<dyn ProgramChannel> {
        let releases = self.handles.take_releases();

        if !releases.is_empty() {
            let _ = self.channel.send_release_objects(&ReleaseObjects {
                objects: releases.into(),
            });
        }

        &self.channel
    }

    #[must_use]
    pub(crate) fn object(&self, id: ObjectId) -> Handle {
        self.handles.object(id)
    }

    pub(crate) fn register_output(&self, program: ProgramId, stdout: Rc<dyn Stdout>) {
        self.programs.register_output(program, stdout);
    }

    pub(crate) fn notice_count(&self) -> u64 {
        self.programs.notice_count()
    }

    pub(crate) fn wait_for_notice(&self, count: u64) -> impl Future<Output = ()> + 'static {
        self.programs.wait_for_notice(count)
    }

    pub(crate) fn take_pause(
        &self,
        programs: impl IntoIterator<Item = ProgramId>,
    ) -> Option<Duration> {
        self.programs.take_pause(programs)
    }

    #[must_use]
    pub fn has_ended(&self, program: ProgramId) -> bool {
        self.programs.has_ended(program)
    }

    pub fn deregister(&self, program: ProgramId) {
        self.programs.deregister(program);
    }
}
