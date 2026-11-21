use std::cell::RefCell;
use std::collections::BTreeMap;

use futures_channel::oneshot;

use crate::protocol::server::{ServiceInfo, StartFailure};

type ServiceResult = Result<ServiceInfo, StartFailure>;

/// The services of the daemon by key: those running and those whose program starts, with the requests that wait until
/// it is ready.
#[derive(Default)]
pub(super) struct ServiceTable {
    entries: RefCell<BTreeMap<String, ServiceState>>,
}

enum ServiceState {
    Start(Vec<oneshot::Sender<ServiceResult>>),
    Active(ServiceInfo),
}

/// What a request for a service gets: the running service, a wait for the one that starts, or the task of starting it.
pub(super) enum ServiceClaim {
    Active(ServiceInfo),
    Wait(oneshot::Receiver<ServiceResult>),
    Start,
}

impl ServiceTable {
    /// The state of the service `key` for a new request; [`ServiceClaim::Start`] makes the caller start it and
    /// [`Self::settle`] it.
    pub(super) fn claim(&self, key: &str) -> ServiceClaim {
        let mut entries = self.entries.borrow_mut();

        match entries.get_mut(key) {
            Some(ServiceState::Active(info)) => ServiceClaim::Active(info.clone()),
            Some(ServiceState::Start(waiters)) => {
                let (sender, receiver) = oneshot::channel();

                waiters.push(sender);

                ServiceClaim::Wait(receiver)
            }
            None => {
                entries.insert(key.to_owned(), ServiceState::Start(Vec::new()));

                ServiceClaim::Start
            }
        }
    }

    /// Records how starting the service `key` ended and passes it to the requests that wait.
    pub(super) fn settle(&self, key: &str, result: &ServiceResult) {
        let mut entries = self.entries.borrow_mut();
        let state = match result {
            Ok(info) => entries.insert(key.to_owned(), ServiceState::Active(info.clone())),
            Err(_) => entries.remove(key),
        };

        if let Some(ServiceState::Start(waiters)) = state {
            for waiter in waiters {
                let _ = waiter.send(result.clone());
            }
        }
    }

    /// The running service `key`.
    pub(super) fn active(&self, key: &str) -> Option<ServiceInfo> {
        match self.entries.borrow().get(key) {
            Some(ServiceState::Active(info)) => Some(info.clone()),
            _ => None,
        }
    }

    /// Forgets the service whose task `task` ended, so the next request starts it again.
    pub(super) fn remove_task_service(&self, task: u64) {
        self.entries
            .borrow_mut()
            .retain(|_, state| !matches!(state, ServiceState::Active(info) if info.task == task));
    }
}
