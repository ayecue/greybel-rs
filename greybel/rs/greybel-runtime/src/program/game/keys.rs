use greybel_io::{Key, Side};

pub(super) trait GameKey {
    fn to_game_name(self) -> String;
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
