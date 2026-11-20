//! Shared helpers for `greyhack-terminal-web` integration tests.

pub mod meshes;
pub mod service;
pub mod ts;

/// Returns `count` newline-separated red `line <index>` outputs.
pub fn output(count: usize) -> String {
    (0..count)
        .map(|index| format!("<color=#ff0000>line</color> {index}"))
        .collect::<Vec<_>>()
        .join("\n")
}
