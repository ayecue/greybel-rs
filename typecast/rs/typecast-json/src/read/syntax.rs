use crate::error::{DecodeFailure, Error, Location};
use crate::read::location::TextLocation;

const MAX_DEPTH: usize = 256;

/// A position in a JSON document that moves over its tokens, failing at the first token that isn't valid JSON. The
/// reader reads through it, so a document it decodes is valid JSON in every byte; after a value error,
/// [`JsonCursor::find_syntax_error`] finds a syntax error of the document, which is reported instead.
pub(crate) struct JsonCursor<'de> {
    pub(crate) text: &'de str,
    pub(crate) index: usize,
    depth: usize,
}

impl<'de> JsonCursor<'de> {
    /// A cursor at the start of `bytes`.
    pub(crate) fn new(bytes: &'de [u8]) -> Result<Self, Error> {
        let text = std::str::from_utf8(bytes).map_err(|_| Error::Decode {
            failure: DecodeFailure::InvalidUtf8,
            location: Location {
                path: String::new(),
                line: 1,
                column: 1,
            },
        })?;

        Ok(Self {
            text,
            index: 0,
            depth: 0,
        })
    }

    /// The first syntax error of the document `text`, if it isn't one JSON value.
    pub(crate) fn find_syntax_error(text: &'de str) -> Option<Error> {
        let mut cursor = Self {
            text,
            index: 0,
            depth: 0,
        };

        cursor.skip_whitespace();

        cursor.skip_value().and_then(|()| cursor.verify_end()).err()
    }

    /// # Errors
    ///
    /// Returns an error when the document continues after its value.
    pub(crate) fn verify_end(&self) -> Result<(), Error> {
        let remainder = self.text[self.index..].trim_start_matches([' ', '\t', '\r', '\n']);

        if !remainder.is_empty() {
            return Err(self.fail_at(
                self.text.len() - remainder.len(),
                "the document continues after its value",
            ));
        }

        Ok(())
    }

    /// Skips the value at the cursor after checking it.
    pub(crate) fn skip_value(&mut self) -> Result<(), Error> {
        match self.peek() {
            Some(b'{') => self.skip_object(),
            Some(b'[') => self.skip_array(),
            Some(b'"') => self.skip_string().map(|_| ()),
            Some(b't') => self.skip_keyword("true"),
            Some(b'f') => self.skip_keyword("false"),
            Some(b'n') => self.skip_keyword("null"),
            Some(b'-' | b'0'..=b'9') => self.skip_number(),
            _ => Err(self.fail_value_start()),
        }
    }

    /// The error of a value that doesn't start at the cursor.
    pub(crate) fn fail_value_start(&self) -> Error {
        match self.peek() {
            Some(_) => self.fail("expected a value"),
            None => self.fail("the input ends before a value"),
        }
    }

    fn skip_object(&mut self) -> Result<(), Error> {
        self.enter()?;
        self.index += 1;
        self.skip_whitespace();

        if self.peek() == Some(b'}') {
            return self.exit(b'}', "");
        }

        loop {
            self.begin_key()?;
            self.skip_string()?;
            self.expect_colon()?;
            self.skip_value()?;

            if self.end_entry(b'}', "expected `,` or `}`")? {
                return Ok(());
            }
        }
    }

    fn skip_array(&mut self) -> Result<(), Error> {
        self.enter()?;
        self.index += 1;
        self.skip_whitespace();

        if self.peek() == Some(b']') {
            return self.exit(b']', "");
        }

        loop {
            self.skip_value()?;

            if self.end_entry(b']', "expected `,` or `]`")? {
                return Ok(());
            }
        }
    }

    /// Fails unless a key starts at the cursor.
    pub(crate) fn begin_key(&self) -> Result<(), Error> {
        if self.peek() == Some(b'"') {
            Ok(())
        } else {
            Err(self.fail("expected a key"))
        }
    }

    /// Moves over the `:` after a key and the whitespace around it.
    pub(crate) fn expect_colon(&mut self) -> Result<(), Error> {
        self.skip_whitespace();

        if self.peek() != Some(b':') {
            return Err(self.fail("expected `:` after a key"));
        }

        self.index += 1;
        self.skip_whitespace();

        Ok(())
    }

    /// Moves over the `,` or `close` after an item or entry and returns whether it was `close`.
    pub(crate) fn end_entry(&mut self, close: u8, message: &'static str) -> Result<bool, Error> {
        self.skip_whitespace();

        match self.peek() {
            Some(b',') => {
                self.index += 1;
                self.skip_whitespace();

                Ok(false)
            }
            Some(byte) if byte == close => {
                self.exit(close, message)?;

                Ok(true)
            }
            _ => Err(self.fail(message)),
        }
    }

    /// Moves into an array or object.
    pub(crate) fn enter(&mut self) -> Result<(), Error> {
        if self.depth == MAX_DEPTH {
            return Err(Error::Decode {
                failure: DecodeFailure::Depth(MAX_DEPTH),
                location: TextLocation::new(self.text).locate("", self.index),
            });
        }

        self.depth += 1;

        Ok(())
    }

    /// Moves over `close`, the end of an array or object.
    pub(crate) fn exit(&mut self, close: u8, message: &'static str) -> Result<(), Error> {
        if self.peek() != Some(close) {
            return Err(self.fail(message));
        }

        self.index += 1;
        self.depth -= 1;

        Ok(())
    }

    /// Moves over the string at the cursor and returns whether it contains escapes.
    pub(crate) fn skip_string(&mut self) -> Result<bool, Error> {
        let bytes = self.text.as_bytes();
        let mut has_escape = false;

        self.index += 1;

        loop {
            self.index = Self::find_string_stop(bytes, self.index);

            match bytes.get(self.index) {
                Some(b'"') => {
                    self.index += 1;

                    return Ok(has_escape);
                }
                Some(b'\\') => {
                    has_escape = true;
                    self.index += 1;
                    self.skip_escape()?;
                }
                Some(0..0x20) => {
                    return Err(self.fail("a string contains a control character; escape it"));
                }
                Some(_) => unreachable!(
                    "a run of plain string bytes ends at a quote, backslash or control character"
                ),
                None => return Err(self.fail("a string isn't closed")),
            }
        }
    }

    /// The index of the first byte from `start` that ends a run of plain string bytes: a quote, a backslash or a
    /// control character. Checks eight bytes at a time.
    fn find_string_stop(bytes: &[u8], start: usize) -> usize {
        const ONES: u64 = u64::from_ne_bytes([0x01; 8]);
        const HIGH_BITS: u64 = u64::from_ne_bytes([0x80; 8]);
        const QUOTES: u64 = u64::from_ne_bytes([b'"'; 8]);
        const BACKSLASHES: u64 = u64::from_ne_bytes([b'\\'; 8]);
        const SPACES: u64 = u64::from_ne_bytes([0x20; 8]);

        let mut index = start;

        while let Some(chunk) = bytes.get(index..index + 8) {
            let word = u64::from_ne_bytes(chunk.try_into().expect("the chunk has eight bytes"));
            let quote = (word ^ QUOTES).wrapping_sub(ONES) & !(word ^ QUOTES);
            let backslash = (word ^ BACKSLASHES).wrapping_sub(ONES) & !(word ^ BACKSLASHES);
            let control = word.wrapping_sub(SPACES) & !word;

            if (quote | backslash | control) & HIGH_BITS != 0 {
                break;
            }

            index += 8;
        }

        while let Some(&byte) = bytes.get(index) {
            if byte == b'"' || byte == b'\\' || byte < 0x20 {
                break;
            }

            index += 1;
        }

        index
    }

    fn skip_escape(&mut self) -> Result<(), Error> {
        let escape = self.peek();

        self.index += 1;

        match escape {
            Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => Ok(()),
            Some(b'u') => self.skip_unicode_escape(),
            _ => {
                self.index -= 1;

                Err(self.fail("an invalid escape"))
            }
        }
    }

    fn skip_unicode_escape(&mut self) -> Result<(), Error> {
        let high = self.parse_hex()?;

        if (0xdc00..0xe000).contains(&high) {
            return Err(self.fail("an unpaired surrogate"));
        }

        if !(0xd800..0xdc00).contains(&high) {
            return Ok(());
        }

        if !self.text[self.index..].starts_with("\\u") {
            return Err(self.fail("an unpaired surrogate"));
        }

        self.index += 2;

        let low = self.parse_hex()?;

        if !(0xdc00..0xe000).contains(&low) {
            return Err(self.fail("an unpaired surrogate"));
        }

        Ok(())
    }

    fn parse_hex(&mut self) -> Result<u32, Error> {
        let digits = self
            .text
            .get(self.index..self.index + 4)
            .filter(|digits| digits.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .ok_or_else(|| self.fail("expected four hex digits"))?;

        self.index += 4;

        Ok(u32::from_str_radix(digits, 16).expect("the digits are hex"))
    }

    /// Moves over the number at the cursor.
    pub(crate) fn skip_number(&mut self) -> Result<(), Error> {
        if self.peek() == Some(b'-') {
            self.index += 1;
        }

        match self.peek() {
            Some(b'0') => self.index += 1,
            Some(b'1'..=b'9') => self.skip_digits(),
            _ => return Err(self.fail("expected a digit")),
        }

        if self.peek() == Some(b'.') {
            self.index += 1;
            self.require_digits()?;
        }

        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.index += 1;

            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.index += 1;
            }

            self.require_digits()?;
        }

        Ok(())
    }

    fn require_digits(&mut self) -> Result<(), Error> {
        if !matches!(self.peek(), Some(b'0'..=b'9')) {
            return Err(self.fail("expected a digit"));
        }

        self.skip_digits();

        Ok(())
    }

    fn skip_digits(&mut self) {
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.index += 1;
        }
    }

    /// Moves over `keyword`, `true`, `false` or `null`.
    pub(crate) fn skip_keyword(&mut self, keyword: &'static str) -> Result<(), Error> {
        if !self.text[self.index..].starts_with(keyword) {
            return Err(self.fail("expected a value"));
        }

        self.index += keyword.len();

        Ok(())
    }

    pub(crate) fn skip_whitespace(&mut self) {
        let bytes = self.text.as_bytes();

        while matches!(bytes.get(self.index), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.index += 1;
        }
    }

    pub(crate) fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.index).copied()
    }

    fn fail(&self, message: &'static str) -> Error {
        self.fail_at(self.index.min(self.text.len()), message)
    }

    fn fail_at(&self, index: usize, message: &'static str) -> Error {
        Error::Decode {
            failure: DecodeFailure::Syntax(message),
            location: TextLocation::new(self.text).locate("", index),
        }
    }
}
