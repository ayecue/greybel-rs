use std::time::Duration;

use greybel_io::{Key, Side};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer};

use super::RequestError;
use crate::server::program::KeyPress;

/// A key press for `poll_input` and any-key `user_input`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeyInput {
    /// Key name as `poll_input` returns it: a character such as `w`, or `UpArrow`, `DownArrow`, `LeftArrow`,
    /// `RightArrow`, `Escape`, `Tab`, `Backspace`, `Delete`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`, `F1` to
    /// `F12`. `Space` and `Enter` name those keys. `LeftShift`, `RightShift`, `LeftControl`, `RightControl`,
    /// `LeftAlt` and `RightAlt` reach only any-key `user_input`; `poll_input` ignores them, as in Grey Hack.
    pub key: String,
    /// Seconds after the program starts at which the key is pressed: 0 by default.
    #[serde(default)]
    pub at_seconds: f64,
    /// Seconds the key stays down: 0 by default, a tap. `poll_input` returns a key that is down on every poll.
    #[serde(default)]
    pub duration_seconds: f64,
    /// Presses the key again every this many seconds, from `at_seconds` to `until_seconds`, each press lasting
    /// `duration_seconds`, as a player taps a key rather than pressing it down. Needs `until_seconds`.
    pub repeat_seconds: Option<f64>,
    /// With `repeat_seconds`: the time of the last possible press, in seconds since the program started.
    pub until_seconds: Option<f64>,
}

impl KeyInput {
    const MIN_REPEAT_SECONDS: f64 = 0.01;
    const REPEAT_LIMIT: usize = 1000;

    pub fn deserialize_optional<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
    where
        D: Deserializer<'de>,
    {
        Option::<String>::deserialize(deserializer).map(|key| key.filter(|key| !key.is_empty()))
    }

    pub fn parse_key_presses(inputs: &[Self]) -> Result<Vec<KeyPress>, RequestError> {
        let mut presses = Vec::new();

        for input in inputs {
            input.append_presses(&mut presses)?;
        }

        presses.sort_by_key(|press| press.time);

        Ok(presses)
    }

    fn append_presses(&self, presses: &mut Vec<KeyPress>) -> Result<(), RequestError> {
        let key =
            Self::parse_key(&self.key).ok_or_else(|| RequestError::UnknownKey(self.key.clone()))?;
        let duration = Self::to_duration(self.duration_seconds);
        let start = Self::to_duration(self.at_seconds);
        let repeat_error = || RequestError::KeyRepeat {
            key: self.key.clone(),
            limit: Self::REPEAT_LIMIT,
        };

        let (interval, end) = match (self.repeat_seconds, self.until_seconds) {
            (None, None) => {
                presses.push(KeyPress {
                    time: start,
                    duration,
                    key,
                });

                return Ok(());
            }
            (Some(repeat), Some(until))
                if repeat.is_finite()
                    && repeat >= Self::MIN_REPEAT_SECONDS
                    && until.is_finite() =>
            {
                (Duration::from_secs_f64(repeat), Self::to_duration(until))
            }
            _ => return Err(repeat_error()),
        };

        if end < start {
            return Err(repeat_error());
        }

        let count = usize::try_from(end.saturating_sub(start).as_nanos() / interval.as_nanos())
            .map_or(usize::MAX, |count| count.saturating_add(1));

        if count > Self::REPEAT_LIMIT {
            return Err(repeat_error());
        }

        presses.extend((0..count).map(|index| KeyPress {
            time: start + interval * u32::try_from(index).unwrap_or(u32::MAX),
            duration,
            key,
        }));

        Ok(())
    }

    fn to_duration(seconds: f64) -> Duration {
        Duration::from_secs_f64(if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        })
    }

    pub fn parse_key(name: &str) -> Option<Key> {
        let mut chars = name.chars();

        if let (Some(char), None) = (chars.next(), chars.next()) {
            return Some(Key::Char(char));
        }

        let key = match name {
            "Space" => Key::Char(' '),
            "Enter" => Key::Enter,
            "Escape" => Key::Escape,
            "Tab" => Key::Tab,
            "Backspace" => Key::Backspace,
            "Delete" => Key::Delete,
            "Insert" => Key::Insert,
            "Home" => Key::Home,
            "End" => Key::End,
            "PageUp" => Key::PageUp,
            "PageDown" => Key::PageDown,
            "UpArrow" => Key::Up,
            "DownArrow" => Key::Down,
            "LeftArrow" => Key::Left,
            "RightArrow" => Key::Right,
            "LeftShift" => Key::Shift(Side::Left),
            "RightShift" => Key::Shift(Side::Right),
            "LeftControl" => Key::Control(Side::Left),
            "RightControl" => Key::Control(Side::Right),
            "LeftAlt" => Key::Alt(Side::Left),
            "RightAlt" => Key::Alt(Side::Right),
            _ => {
                let number = name.strip_prefix('F')?.parse::<u8>().ok()?;

                return (1..=12).contains(&number).then_some(Key::F(number));
            }
        };

        Some(key)
    }
}
