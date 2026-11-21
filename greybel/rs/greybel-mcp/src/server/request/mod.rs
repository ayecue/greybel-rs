//! Request handling the tools share: the requested source and its project, errors, and locations in messages.

mod breakpoint;
mod error;
mod hook_version;
mod key_input;
mod location;
mod optional_text;
mod program_selection;
mod project;
mod source_document;

pub(crate) use breakpoint::BreakpointRequest;
pub(crate) use error::{RequestError, into_tool_contents};
pub(crate) use hook_version::HookVersionWarning;
pub(crate) use key_input::KeyInput;
pub(crate) use location::{BuildFailureText, LaunchFailureText, Location};
pub(crate) use optional_text::OptionalText;
pub(crate) use program_selection::ProgramSelection;
pub(crate) use project::{OutputMode, RequestProject};
pub(crate) use source_document::SourceDocument;
