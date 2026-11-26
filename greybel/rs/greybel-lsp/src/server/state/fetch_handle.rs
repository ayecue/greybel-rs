use greybel_documents::{DependencyResolver, ResourceRequest, Uri};

use crate::message::RequestId;

pub(in crate::server) struct PendingFetch {
    pub entry: Uri,
    pub resolver: DependencyResolver,
    pub batch: Vec<ResourceRequest>,
}

#[derive(Default)]
pub(in crate::server) struct FetchHandle {
    pub active_fetches: Vec<PendingFetch>,
    pub import_search_queries: Vec<(RequestId, Uri)>,
}

impl FetchHandle {
    pub(in crate::server) fn has_active_fetch(&self, uri: &Uri) -> bool {
        self.active_fetches.iter().any(|fetch| fetch.entry == *uri)
    }

    pub(in crate::server) fn cancel(&mut self, uri: &Uri) {
        self.active_fetches.retain(|fetch| fetch.entry != *uri);
    }
}
