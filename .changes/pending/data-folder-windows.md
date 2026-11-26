---
rs/greybel-data-manager: patch
ts/greybel-daemon-client: patch
---

On Windows without `APPDATA`, or with an empty one, the TypeScript daemon client looks for the daemon's token in `greybel` of the system's temporary folder, as the Rust daemon and clients do, instead of `~/AppData/Roaming`; an empty `APPDATA` counts as unset in Rust too.
