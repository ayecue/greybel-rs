use std::time::Duration;

use greybel_interpreter::Profile;

use super::{FunctionProfile, ProfileReport, SourceLocation};

impl From<Profile> for ProfileReport<'static> {
    fn from(profile: Profile) -> Self {
        let functions = profile
            .functions
            .into_iter()
            .map(|function| FunctionProfile {
                name: function.name,
                location: function.location.as_ref().map(SourceLocation::from),
                calls: function.calls,
                last_call_microseconds: function.last_call.to_microseconds(),
                total_microseconds: function.total.to_microseconds(),
                self_microseconds: function.self_time.to_microseconds(),
                wait_microseconds: function.wait_time.to_microseconds(),
            })
            .collect::<Vec<_>>();

        Self {
            functions: functions.into(),
        }
    }
}

trait MicrosecondConversion {
    fn to_microseconds(self) -> u64;
}

impl MicrosecondConversion for Duration {
    fn to_microseconds(self) -> u64 {
        u64::try_from(self.as_micros()).unwrap_or(u64::MAX)
    }
}
