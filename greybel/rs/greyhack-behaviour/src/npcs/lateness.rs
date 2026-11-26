use crate::{SECONDS_PER_DAY, day_of_year};

pub const LATE_STRIKES_TO_FIRE: u8 = 3;
pub const HIRED_RECENTLY_DAYS: u64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lateness {
    pub late: bool,
    pub is_complete: bool,
}

#[must_use]
pub fn calculate_lateness(wake_up: Option<u64>, day_alarm: u32, at: u64) -> Lateness {
    if day_alarm > day_of_year(at) {
        return Lateness {
            late: false,
            is_complete: false,
        };
    }

    let late = wake_up.is_some_and(|wake_up| wake_up > at % SECONDS_PER_DAY);

    Lateness {
        late,
        is_complete: !late && wake_up.is_some(),
    }
}

#[must_use]
pub fn calculate_pending_wake_up(wake_up: Option<u64>, day_alarm: u32, now: u64) -> Option<u64> {
    let today = day_of_year(now);
    let midnight = now / SECONDS_PER_DAY * SECONDS_PER_DAY;
    let alarm_day = if day_alarm == today + 1 {
        midnight + SECONDS_PER_DAY
    } else if day_alarm <= today {
        midnight
    } else {
        return None;
    };

    wake_up
        .map(|wake_up| alarm_day + wake_up)
        .filter(|wake_up| *wake_up > now)
}

#[must_use]
pub const fn requires_dismissal(strikes: u8) -> bool {
    strikes >= LATE_STRIKES_TO_FIRE
}

#[must_use]
pub fn is_recent_hire(hire_time: Option<u64>, at: u64) -> bool {
    hire_time.is_some_and(|hire_time| {
        at.saturating_sub(hire_time) < HIRED_RECENTLY_DAYS * SECONDS_PER_DAY
    })
}
