use std::rc::Rc;
use std::time::Duration;

use greybel_io::{Key, Side, Stdin};
use greyhack_message_hook_client::Context;

pub(super) trait GameKey {
    fn to_game_name(self) -> String;
}

/// Sends the keys of the runtime's input to a game program's `poll_input` as Grey Hack's terminal does
/// (`Terminal.UpdatePollInput` and `ResetPollInput`): the key's name when a key goes down or changes, "" when it
/// goes up. A key that stays down is sent again every `REPEAT_INTERVAL`, as the keyboard's repeat does for a player,
/// since the game drops input that arrives before the program's terminal is registered.
pub(super) struct PollKeyRelay {
    current: String,
    time_since_send: Duration,
}

impl PollKeyRelay {
    pub const INTERVAL: Duration = Duration::from_millis(20);
    const REPEAT_INTERVAL: Duration = Duration::from_millis(250);

    pub const fn new() -> Self {
        Self {
            current: String::new(),
            time_since_send: Duration::ZERO,
        }
    }

    pub async fn relay(&mut self, stdin: &Rc<dyn Stdin>, context: &Context) {
        let name = stdin
            .try_read_key("")
            .await
            .ok()
            .flatten()
            .and_then(Self::create_poll_name)
            .unwrap_or_default();

        self.time_since_send += Self::INTERVAL;

        let is_repeat = !name.is_empty() && self.time_since_send >= Self::REPEAT_INTERVAL;

        if name != self.current || is_repeat {
            let _ = context.send_input(&name).await;

            self.current = name;
            self.time_since_send = Duration::ZERO;
        }
    }

    /// As `Terminal.GetPollInput` names keys: modifier keys are never sent, Enter is "Enter".
    fn create_poll_name(key: Key) -> Option<String> {
        match key {
            Key::Shift(_) | Key::Control(_) | Key::Alt(_) => None,
            Key::Enter => Some("Enter".to_owned()),
            key => Some(key.to_game_name()),
        }
    }
}

impl GameKey for Key {
    fn to_game_name(self) -> String {
        let name = match self {
            Key::Char(char) => return char.to_string(),
            Key::Enter => "",
            Key::Escape => "Escape",
            Key::Tab => "Tab",
            Key::Backspace => "Backspace",
            Key::Delete => "Delete",
            Key::Insert => "Insert",
            Key::Home => "Home",
            Key::End => "End",
            Key::PageUp => "PageUp",
            Key::PageDown => "PageDown",
            Key::Up => "UpArrow",
            Key::Down => "DownArrow",
            Key::Left => "LeftArrow",
            Key::Right => "RightArrow",
            Key::F(number) => return format!("F{number}"),
            Key::Shift(side) => return format!("{}Shift", side.to_game_name()),
            Key::Control(side) => return format!("{}Control", side.to_game_name()),
            Key::Alt(side) => return format!("{}Alt", side.to_game_name()),
        };

        name.to_owned()
    }
}

impl GameKey for Side {
    fn to_game_name(self) -> String {
        match self {
            Self::Left => "Left",
            Self::Right => "Right",
        }
        .to_owned()
    }
}
