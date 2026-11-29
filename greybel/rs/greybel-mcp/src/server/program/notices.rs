use greybel_runtime::protocol::BreakpointResolution;

use super::FunctionProfileTable;
use crate::server::request::HookVersionWarning;

#[derive(Default)]
pub struct NoticeContainer {
    pub hook_version_warning: Option<HookVersionWarning>,
    pub function_profile: Option<FunctionProfileTable>,
    pub breakpoint_resolutions: Vec<BreakpointResolution<'static>>,
}
