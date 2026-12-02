use greybel_runtime::protocol::BreakpointResolution;

use super::{FunctionProfileTable, LayoutTimeList, LineProfileTable};
use crate::server::request::HookVersionWarning;

#[derive(Default)]
pub struct NoticeContainer {
    pub hook_version_warning: Option<HookVersionWarning>,
    pub function_profile: Option<FunctionProfileTable>,
    pub line_profile: Option<LineProfileTable>,
    pub breakpoint_resolutions: Vec<BreakpointResolution<'static>>,
    pub layout_times: LayoutTimeList,
    /// The runtime's messages about the launch, such as uploaded assets.
    pub messages: Vec<String>,
    /// Messages about a source line, such as a failed breakpoint condition, by file and line; a stop at that line
    /// shows them.
    pub line_messages: Vec<(String, u32, String)>,
}
