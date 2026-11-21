use std::time::Duration;

use greybel_io::{Key, Side};
use schemars::JsonSchema;
use serde::Deserialize;

use super::RequestError;
use crate::server::program::KeyPress;

/// A key press for `poll_input` and any-key `user_input`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct KeyInput {
    /// Key name as `poll_input` returns it: a character such as `w`, or `UpArrow`, `DownArrow`, `LeftArrow`,
    /// `RightArrow`, `Escape`, `Tab`, `Backspace`, `Delete`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`, `F1` to
    /// `F12`, `LeftShift`, `RightShift`, `LeftControl`, `RightControl`, `LeftAlt`, `RightAlt`. `Space` and `Enter`
    /// name those keys.
    pub key: String,
    /// Seconds after the program starts at which the key is pressed: 0 by default.
    #[serde(default)]
    pub at_seconds: f64,
    /// Seconds the key stays down: 0 by default, a tap. `poll_input` returns a key that is down on every poll.
    #[serde(default)]
    pub duration_seconds: f64,
}

impl KeyInput {
    /// The key presses of `inputs`, in the order they are pressed.
    pub fn key_presses(inputs: &[Self]) -> Result<Vec<KeyPress>, RequestError> {
        let mut presses = inputs
            .iter()
            .map(|input| {
                let key = Self::key_of(&input.key)
                    .ok_or_else(|| RequestError::UnknownKey(input.key.clone()))?;

                Ok(KeyPress {
                    at: Self::duration(input.at_seconds),
                    duration: Self::duration(input.duration_seconds),
                    key,
                })
            })
            .collect::<Result<Vec<_>, RequestError>>()?;

        presses.sort_by_key(|press| press.at);

        Ok(presses)
    }

    fn duration(seconds: f64) -> Duration {
        Duration::from_secs_f64(if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        })
    }

    /// Parses `name` as a character or a key name such as `UpArrow`, `Space` or `F1`.
    pub fn key_of(name: &str) -> Option<Key> {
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
