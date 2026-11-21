//! Grey Hack itself: the headless game and a mock of its message-hook plugin.

#[cfg(feature = "game")]
pub mod headless;
#[cfg(feature = "message-hook")]
pub mod message_hook;
