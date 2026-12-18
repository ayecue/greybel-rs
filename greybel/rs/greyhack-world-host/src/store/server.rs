use std::io;
use std::path::PathBuf;

use duplex_core::{Channel, ChannelOptions, Driver, NextMessage, Responder, Transport};
use duplex_driver_process::{HandlerError, HandlerThread};

use super::{StoreError, WorldStore};
use crate::bindings::world_list::WorldListEntry;
use crate::bindings::world_store_provider::{
    DeleteWorld, DeletionFailure, ListWorlds, Store, StoreFailure, StoreRouter,
};

pub(crate) struct WorldStoreServer<D: Driver> {
    channel: Channel<Store, D>,
}

struct StoreHandler {
    thread: HandlerThread<WorldStore>,
}

impl<D: Driver> WorldStoreServer<D> {
    pub(crate) fn new(transport: &Transport<D>, folder: PathBuf) -> io::Result<Self> {
        let channel = Channel::new(transport, ChannelOptions::default());
        let thread = HandlerThread::start("greyhack-world-store", move || WorldStore::new(folder))?;

        StoreHandler { thread }.attach(&channel);

        Ok(Self { channel })
    }

    pub(crate) async fn serve(self) {
        self.channel.close_event().await;
    }
}

impl StoreRouter for StoreHandler {
    fn handle_list_worlds(
        &self,
        _message: ListWorlds,
        responder: Responder<Vec<WorldListEntry>, StoreFailure>,
        _next: NextMessage<ListWorlds>,
    ) {
        self.thread.respond(responder, |store| {
            store.list().map_err(|error| StoreFailure::Storage {
                message: error.to_string(),
            })
        });
    }

    fn handle_delete_world(
        &self,
        message: DeleteWorld<'static>,
        responder: Responder<WorldListEntry, DeletionFailure>,
        _next: NextMessage<DeleteWorld<'static>>,
    ) {
        let seed = message.seed.into_owned();

        self.thread
            .respond(responder, move |store| match store.delete(&seed) {
                Ok(Some(entry)) => Ok(entry),
                Ok(None) => Err(DeletionFailure::Absent { seed }),
                Err(StoreError::Busy { seed }) => Err(DeletionFailure::Busy { seed }),
                Err(error) => Err(DeletionFailure::Storage {
                    message: error.to_string(),
                }),
            });
    }
}

impl TryFrom<HandlerError> for StoreFailure {
    type Error = HandlerError;

    fn try_from(error: HandlerError) -> Result<Self, HandlerError> {
        Ok(Self::Storage {
            message: error.to_string(),
        })
    }
}

impl TryFrom<HandlerError> for DeletionFailure {
    type Error = HandlerError;

    fn try_from(error: HandlerError) -> Result<Self, HandlerError> {
        Ok(Self::Storage {
            message: error.to_string(),
        })
    }
}
