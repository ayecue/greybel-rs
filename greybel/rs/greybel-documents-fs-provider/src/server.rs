//! Handles a program's file reads on the documents protocol's editor side using an [`FsProvider`].

use std::rc::Rc;

use duplex_core::{Channel, Driver};
use greybel_documents::{ResourceProvider, Uri};
use greybel_documents_host_provider::protocol::{Editor, FindFiles, ReadFile};

use crate::FsProvider;

/// Reads the documents a program requests through `provider`: its files in memory, else on disk.
pub struct DocumentServer;

impl DocumentServer {
    pub fn serve<D: Driver>(channel: &Channel<Editor, D>, provider: FsProvider) {
        let provider = Rc::new(provider);

        channel.handle({
            let provider = Rc::clone(&provider);

            move |request: ReadFile<'static>, response, _next| {
                let content = Uri::parse(&request.uri).ok().and_then(|uri| {
                    ResourceProvider::read(provider.as_ref(), &uri)
                        .ok()
                        .flatten()
                });

                response.respond(content);
            }
        });
        channel.handle(move |request: FindFiles<'static>, response, _next| {
            let uris = provider
                .find(&request.include, request.exclude.as_deref())
                .iter()
                .map(ToString::to_string)
                .collect();

            response.respond(uris);
        });
    }
}
