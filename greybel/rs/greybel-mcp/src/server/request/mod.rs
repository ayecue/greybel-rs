//! Request handling the tools share: the requested source and its project, errors, and locations in messages.

mod error;
mod hook_version;
mod key_input;
mod location;
mod project;
mod source;

pub(crate) use error::{RequestError, into_tool_contents};
pub(crate) use hook_version::HookVersionWarning;
pub(crate) use key_input::KeyInput;
pub(crate) use location::{BuildFailureText, LaunchFailureText, Location};
pub(crate) use project::{OutputMode, RequestProject};
pub(crate) use source::Source;
