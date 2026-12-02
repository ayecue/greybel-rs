use std::fmt::Write;

/// The secret a page's injected scripts pass to the command function, so the page's own scripts cannot send
/// commands to the plugin.
#[derive(Clone, PartialEq, Eq)]
pub struct ViewToken(String);

impl ViewToken {
    /// Length of the hexadecimal text.
    pub const LENGTH: usize = 32;

    pub fn generate() -> Result<Self, getrandom::Error> {
        let mut bytes = [0_u8; Self::LENGTH / 2];

        getrandom::fill(&mut bytes)?;

        let mut text = String::with_capacity(Self::LENGTH);

        for byte in bytes {
            let _ = write!(text, "{byte:02x}");
        }

        Ok(Self(text))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
