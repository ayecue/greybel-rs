use std::time::Duration;

use greyhack_terminal_video::FrameSelection;
use schemars::JsonSchema;
use serde::Deserialize;

use super::RequestError;

/// Frames to show: each frame is the terminal after one output batch, which is one update of what the player
/// sees.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FramesRequest {
    /// Number of frames spread evenly, the first and the last included: default 6, at most 24.
    pub count: Option<usize>,
    /// Instead of `count`: the latest frame at every interval of this many seconds, and the last frame; at most the
    /// last 24.
    pub every_seconds: Option<f64>,
    /// Returns each frame as its own image instead of one contact sheet with all of them.
    #[serde(default)]
    pub separate: bool,
}

impl FramesRequest {
    const COUNT: usize = 6;

    pub fn resolve_selection(&self) -> Result<FrameSelection, RequestError> {
        match (self.count, self.every_seconds) {
            (Some(_), Some(_)) => Err(RequestError::FrameSelection),
            (_, Some(seconds)) if seconds.is_finite() && seconds > 0.0 => {
                Ok(FrameSelection::Interval(Duration::from_secs_f64(seconds)))
            }
            (_, Some(_)) => Err(RequestError::FrameSelection),
            (count, None) => Ok(FrameSelection::Count(count.unwrap_or(Self::COUNT))),
        }
    }
}
