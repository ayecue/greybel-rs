use greybel_interpreter::Profile;

use super::{FunctionProfile, ProfileReport, SourceLocation};

pub(crate) fn create_profile_report(profile: Profile) -> ProfileReport<'static> {
    let functions = profile
        .functions
        .into_iter()
        .map(|function| FunctionProfile {
            name: function.name,
            location: function.location.as_ref().map(SourceLocation::from),
            calls: function.calls,
            total_microseconds: microseconds(function.total),
            self_microseconds: microseconds(function.self_time),
            wait_microseconds: microseconds(function.wait_time),
        })
        .collect::<Vec<_>>();

    ProfileReport {
        functions: functions.into(),
    }
}

fn microseconds(duration: std::time::Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}
