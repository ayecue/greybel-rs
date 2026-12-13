use std::time::Duration;

use crate::schema::Key;

/// The keys down at a terminal that sends characters and no key-ups, derived from the keyboard's repeat: a key that
/// stays down sends its character, again after the repeat delay, and then at the repeat rate. A key is down from its
/// first character until no character of it arrived for `FIRST_REPEAT_WINDOW`, or for `REPEAT_WINDOW` once it
/// repeated. The keyboard repeats only the key pressed last, so a key that repeated before another key's press stays
/// down until `FIRST_REPEAT_WINDOW` after that press. Only the characters count for `poll_input`: a key is down for it
/// while its repeats arrive, so a tap is read once.
#[derive(Debug, Default)]
pub struct KeyRepeat {
    keys: Vec<ActiveKey>,
    previous_time: Duration,
}

#[derive(Debug)]
struct ActiveKey {
    key: Key,
    last_time: Duration,
    has_repeat: bool,
    /// The earliest release, set by another key's press.
    carry_time: Duration,
}

impl ActiveKey {
    fn release_time(&self) -> Duration {
        let window = if self.has_repeat {
            KeyRepeat::REPEAT_WINDOW
        } else {
            KeyRepeat::FIRST_REPEAT_WINDOW
        };

        (self.last_time + window).max(self.carry_time)
    }
}

impl KeyRepeat {
    /// Longer than the usual repeat delays, 0.25 to 0.66 seconds.
    pub const FIRST_REPEAT_WINDOW: Duration = Duration::from_millis(700);
    /// `poll_input` reads keys at most every 250 ms, so a call's presses arrived up to that long before it: a key that
    /// was still down then continues with them.
    pub const POLL_INTERVAL: Duration = Duration::from_millis(250);
    /// Longer than the usual repeat intervals, 30 to 90 milliseconds, with room for the terminal's delivery delays.
    pub const REPEAT_WINDOW: Duration = Duration::from_millis(250);

    /// `presses` is in arrival order.
    pub fn record_presses(&mut self, presses: &[Key], time: Duration) {
        let arrival_time = self
            .previous_time
            .max(time.saturating_sub(Self::POLL_INTERVAL));

        self.keys
            .retain(|active| active.release_time() > arrival_time);
        self.previous_time = time;

        for &key in presses {
            if let Some(active) = self.keys.iter_mut().find(|active| active.key == key) {
                active.last_time = time;
                active.has_repeat = true;

                continue;
            }

            for active in self.keys.iter_mut().filter(|active| active.has_repeat) {
                active.carry_time = active.carry_time.max(time + Self::FIRST_REPEAT_WINDOW);
            }

            self.keys.push(ActiveKey {
                key,
                last_time: time,
                has_repeat: false,
                carry_time: Duration::ZERO,
            });
        }
    }

    /// Oldest press first.
    #[must_use]
    pub fn active_keys(&self, time: Duration) -> Vec<Key> {
        self.keys
            .iter()
            .filter(|active| active.release_time() > time)
            .map(|active| active.key)
            .collect()
    }

    /// Oldest press first.
    #[must_use]
    pub fn repeat_keys(&self, time: Duration) -> Vec<Key> {
        self.keys
            .iter()
            .filter(|active| active.has_repeat && active.last_time + Self::REPEAT_WINDOW > time)
            .map(|active| active.key)
            .collect()
    }
}
