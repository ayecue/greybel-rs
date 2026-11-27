use super::FunctionProfileTable;
use crate::server::request::HookVersionWarning;

/// What the runtime reports about a run besides its output and stops.
#[derive(Default)]
pub struct NoticeContainer {
    pub hook_version_warning: Option<HookVersionWarning>,
    pub function_profile: Option<FunctionProfileTable>,
}
