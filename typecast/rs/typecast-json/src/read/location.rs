use crate::error::Location;

/// The line and column of a byte offset of a document, computed only for an error.
pub(crate) struct TextLocation<'de> {
    text: &'de str,
}

impl<'de> TextLocation<'de> {
    pub(crate) fn new(text: &'de str) -> Self {
        Self { text }
    }

    /// The location of the byte `index`, with lines and columns starting at 1 and columns counting characters.
    pub(crate) fn locate(&self, path: impl Into<String>, index: usize) -> Location {
        let before = &self.text.as_bytes()[..index];
        let line_start = before
            .iter()
            .rposition(|&byte| byte == b'\n')
            .map_or(0, |newline| newline + 1);
        let line = before.split(|&byte| byte == b'\n').count();
        let column = self.text[line_start..index].chars().count() + 1;

        Location {
            path: path.into(),
            line: u32::try_from(line).unwrap_or(u32::MAX),
            column: u32::try_from(column).unwrap_or(u32::MAX),
        }
    }
}
