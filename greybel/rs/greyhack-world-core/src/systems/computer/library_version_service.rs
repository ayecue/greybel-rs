use greyhack_world_effects::BoxFuture;

use crate::{ComputerId, Result, WorldRef};

pub trait LibraryVersionService {
    /// Preserves zones and weaknesses (`RedGlobal.ShouldRestore`).
    fn set_library_version<'a>(
        &'a self,
        world: &'a WorldRef,
        computer: ComputerId,
        path: &'a str,
        version: &'a str,
    ) -> BoxFuture<'a, Result<bool>> {
        let _ = (world, computer, path, version);

        Box::pin(async { Ok(false) })
    }
}
