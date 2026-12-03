use crate::Key;

/// A key as a snapshot carries it: the [`Key`] value of a key `poll_input` names, such as `LeftArrow`, else the UTF-16
/// code unit of the one character `poll_input` returns. Grey Hack never returns control characters, so the named keys
/// take values below the first printable character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalKey(pub u16);

impl TerminalKey {
    const FIRST_CHARACTER: u16 = 32;

    /// The code of a text `poll_input` returns; `None` for any other text.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        if let Ok(key) = text.parse::<Key>() {
            return u16::try_from(u32::from(key)).ok().map(Self);
        }

        let mut units = text.encode_utf16();
        let unit = units.next()?;

        (units.next().is_none() && !Self::is_control(unit)).then_some(Self(unit))
    }

    /// The text `poll_input` returns for the key; `None` for a code no key has.
    #[must_use]
    pub fn to_text(self) -> Option<String> {
        if self.0 < Self::FIRST_CHARACTER {
            return Key::try_from(u32::from(self.0))
                .ok()
                .map(|key| typedef_core::RecordKey::as_key(&key).to_owned());
        }

        if Self::is_control(self.0) {
            return None;
        }

        String::from_utf16(&[self.0]).ok()
    }

    fn is_control(unit: u16) -> bool {
        unit < Self::FIRST_CHARACTER || (0x7f..=0x9f).contains(&unit)
    }
}
