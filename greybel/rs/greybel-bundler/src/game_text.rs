use std::fmt;

/// Text as Grey Hack handles it: its length in UTF-16 units, as the game's C# strings count, and written as a
/// GreyScript string literal.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GameText<'a>(pub &'a str);

impl GameText<'_> {
    pub(crate) fn len(self) -> usize {
        self.0.encode_utf16().count()
    }
}

impl fmt::Display for GameText<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{}\"", self.0.replace('"', "\"\""))
    }
}

/// Texts written as the items of a GreyScript list literal: `"a","b"`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GameTextList<'a>(pub &'a [String]);

impl fmt::Display for GameTextList<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, text) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str(",")?;
            }

            write!(f, "{}", GameText(text))?;
        }

        Ok(())
    }
}

/// A count written with thousands separators, as in `160,000`.
pub(crate) struct CharacterCount(pub usize);

impl fmt::Display for CharacterCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let digits = self.0.to_string();

        for (index, digit) in digits.chars().enumerate() {
            if index > 0 && (digits.len() - index).is_multiple_of(3) {
                f.write_str(",")?;
            }

            write!(f, "{digit}")?;
        }

        Ok(())
    }
}
