use std::cell::RefCell;
use std::collections::BTreeMap;

use greybel_runtime::protocol::PackModuleDifference;

/// The `build.pack` modules whose difference from their entry's files a run of this server noted, each with the hash
/// of the module the files generated then.
#[derive(Default)]
pub struct PackNoteLog(RefCell<BTreeMap<String, u64>>);

impl PackNoteLog {
    /// Records the module and whether no run noted it before with this content.
    pub fn insert(&self, module: &PackModuleDifference) -> bool {
        self.0
            .borrow_mut()
            .insert(module.path.clone(), module.content_hash)
            != Some(module.content_hash)
    }
}
