use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use duplex_core::{Channel, CloseFuture, Transport};

use super::super::Platform;
use super::super::bridge::ChannelBridge;
use crate::protocol::host::Host;
use crate::protocol::server::{Server, Workspace};

/// A connection to the daemon: its daemon-protocol channel and what it registered.
struct ConnectionEntry<P: Platform> {
    channel: Channel<Server, P::Driver>,
    transport: Transport<P::Driver>,
    watches_tasks: bool,
    workspaces: Vec<Workspace>,
    /// Task whose channels this connection carries.
    controlled_task: Option<u64>,
    /// Relays of this connection's channels to services, which `ConnectService` requested.
    service_bridges: Vec<Rc<ChannelBridge<P::Driver>>>,
}

/// A connection's daemon-host channel, which administers the daemon whatever version of the daemon protocol the
/// connection speaks.
struct HostEntry<P: Platform> {
    channel: Channel<Host, P::Driver>,
    /// Retains the connection while its daemon-protocol channel is refused.
    _transport: Transport<P::Driver>,
}

/// A connection the daemon removed once it closed.
pub(in crate::daemon) struct ConnectionRemoval {
    /// The task whose channels it carried.
    pub(in crate::daemon) controlled_task: Option<u64>,
}

/// The daemon's connections by id, with their daemon-protocol and daemon-host channels.
pub(in crate::daemon) struct ConnectionTable<P: Platform> {
    entries: RefCell<BTreeMap<u64, ConnectionEntry<P>>>,
    hosts: RefCell<BTreeMap<u64, HostEntry<P>>>,
    next_id: Cell<u64>,
}

impl<P: Platform> Default for ConnectionTable<P> {
    fn default() -> Self {
        Self {
            entries: RefCell::default(),
            hosts: RefCell::default(),
            next_id: Cell::new(1),
        }
    }
}

impl<P: Platform> ConnectionTable<P> {
    /// A new connection id, for the handlers of a connection [`Self::add`] adds.
    pub(in crate::daemon) fn reserve_id(&self) -> u64 {
        let id = self.next_id.get();

        self.next_id.set(id + 1);

        id
    }

    /// Adds connection `id` of `transport` with its daemon-protocol `channel` and daemon-host `host` channel.
    pub(in crate::daemon) fn add(
        &self,
        id: u64,
        transport: Transport<P::Driver>,
        channel: Channel<Server, P::Driver>,
        host: Channel<Host, P::Driver>,
    ) {
        self.hosts.borrow_mut().insert(
            id,
            HostEntry {
                channel: host,
                _transport: transport.clone(),
            },
        );
        self.entries.borrow_mut().insert(
            id,
            ConnectionEntry {
                channel,
                transport,
                watches_tasks: false,
                workspaces: Vec::new(),
                controlled_task: None,
                service_bridges: Vec::new(),
            },
        );
    }

    pub(in crate::daemon) fn remove_host(&self, id: u64) {
        self.hosts.borrow_mut().remove(&id);
    }

    /// Removes connection `id` and releases its relays to services.
    pub(in crate::daemon) fn remove(&self, id: u64) -> Option<ConnectionRemoval> {
        let entry = self.entries.borrow_mut().remove(&id)?;

        for bridge in &entry.service_bridges {
            bridge.release();
        }

        Some(ConnectionRemoval {
            controlled_task: entry.controlled_task,
        })
    }

    pub(in crate::daemon) fn is_empty(&self) -> bool {
        self.entries.borrow().is_empty() && self.hosts.borrow().is_empty()
    }

    pub(in crate::daemon) fn transport(&self, id: u64) -> Option<Transport<P::Driver>> {
        self.entries
            .borrow()
            .get(&id)
            .map(|entry| entry.transport.clone())
    }

    pub(in crate::daemon) fn controlled_task(&self, id: u64) -> Option<u64> {
        self.entries
            .borrow()
            .get(&id)
            .and_then(|entry| entry.controlled_task)
    }

    pub(in crate::daemon) fn set_controlled_task(&self, id: u64, task: Option<u64>) {
        if let Some(entry) = self.entries.borrow_mut().get_mut(&id) {
            entry.controlled_task = task;
        }
    }

    /// Makes connection `id` control no task when it controls `task`.
    pub(in crate::daemon) fn release_task(&self, id: u64, task: u64) {
        if let Some(entry) = self.entries.borrow_mut().get_mut(&id)
            && entry.controlled_task == Some(task)
        {
            entry.controlled_task = None;
        }
    }

    /// Adds `bridge` to the relays of connection `id`, or releases it when the connection closed meanwhile.
    pub(in crate::daemon) fn add_service_bridge(
        &self,
        id: u64,
        bridge: Rc<ChannelBridge<P::Driver>>,
    ) {
        match self.entries.borrow_mut().get_mut(&id) {
            Some(entry) => entry.service_bridges.push(bridge),
            None => bridge.release(),
        }
    }

    pub(in crate::daemon) fn watch(&self, id: u64) {
        if let Some(entry) = self.entries.borrow_mut().get_mut(&id) {
            entry.watches_tasks = true;
        }
    }

    /// The daemon-protocol channels of the connections that watch tasks.
    pub(in crate::daemon) fn watchers(&self) -> Vec<Channel<Server, P::Driver>> {
        self.entries
            .borrow()
            .values()
            .filter(|entry| entry.watches_tasks)
            .map(|entry| entry.channel.clone())
            .collect()
    }

    pub(in crate::daemon) fn open_workspace(&self, id: u64, workspace: Workspace) {
        if let Some(entry) = self.entries.borrow_mut().get_mut(&id) {
            entry
                .workspaces
                .retain(|open| open.folder != workspace.folder);
            entry.workspaces.push(workspace);
        }
    }

    pub(in crate::daemon) fn workspaces(&self) -> Vec<Workspace> {
        self.entries
            .borrow()
            .values()
            .flat_map(|entry| entry.workspaces.iter().cloned())
            .collect()
    }

    /// Completes once the daemon-host channel of connection `id` closed; `None` without one.
    pub(in crate::daemon) fn host_close_event(&self, id: u64) -> Option<CloseFuture> {
        self.hosts
            .borrow()
            .get(&id)
            .map(|entry| entry.channel.close_event())
    }
}
