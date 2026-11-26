use std::borrow::Cow;

use typedef_core::{Validation, ValidationError};

use crate::JsonKey;
use crate::error::{DecodeFailure, Error};
use crate::read::location::TextLocation;
use crate::read::path::{JsonPath, PathSegment};
use crate::read::syntax::JsonCursor;

/// Reads typedef values from a JSON document in one pass over its bytes, checking each token it reads or skips.
/// Errors report the path, line and column of the value that fails, or the first syntax error of a document that
/// isn't JSON.
pub struct JsonReader<'de> {
    cursor: JsonCursor<'de>,
    encoding_error: Option<Error>,
    value_start: usize,
    key_start: usize,
    path: JsonPath<'de>,
    minor: u16,
    validates: bool,
    rejects_unknown_fields: bool,
    skips_unknown_record_keys: bool,
}

/// The byte offset where a value starts, for an error reported after the value was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsonOffset(usize);

impl<'de> JsonReader<'de> {
    /// A reader of the document `bytes`; a document that isn't UTF-8 fails the first read.
    pub fn new(bytes: &'de [u8]) -> Self {
        let (cursor, encoding_error) = match JsonCursor::new(bytes) {
            Ok(cursor) => (cursor, None),
            Err(error) => (
                JsonCursor::new(b"").expect("an empty document is UTF-8"),
                Some(error),
            ),
        };

        Self {
            cursor,
            encoding_error,
            value_start: 0,
            key_start: 0,
            path: JsonPath::default(),
            minor: typecast_core::NEWEST_MINOR,
            validates: false,
            rejects_unknown_fields: false,
            skips_unknown_record_keys: false,
        }
    }

    #[must_use]
    pub fn with_minor(mut self, minor: u16) -> Self {
        self.minor = minor;

        self
    }

    #[must_use]
    pub fn with_validation(mut self, validates: bool) -> Self {
        self.validates = validates;

        self
    }

    /// Fails for an object entry that isn't a field of its struct or variant, such as a misspelled one, instead of
    /// skipping it as a field of a newer minor.
    #[must_use]
    pub fn with_unknown_field_rejection(mut self, rejects: bool) -> Self {
        self.rejects_unknown_fields = rejects;

        self
    }

    /// Skips a record entry whose key isn't a member of the record's key enumeration, such as a member of a newer
    /// version of the enumeration, instead of failing.
    #[must_use]
    pub fn with_unknown_record_key_skip(mut self, skips: bool) -> Self {
        self.skips_unknown_record_keys = skips;

        self
    }

    pub fn minor(&self) -> u16 {
        self.minor
    }

    pub fn validates(&self) -> bool {
        self.validates
    }

    pub fn rejects_unknown_fields(&self) -> bool {
        self.rejects_unknown_fields
    }

    /// Moves to the start of the next value and returns its offset.
    ///
    /// # Errors
    ///
    /// Returns an error for a document that isn't UTF-8 or has no value at the reader.
    pub fn begin_value(&mut self) -> Result<JsonOffset, Error> {
        if let Some(error) = &self.encoding_error {
            return Err(error.clone());
        }

        self.cursor.skip_whitespace();
        self.value_start = self.cursor.index;

        if !matches!(
            self.cursor.peek(),
            Some(b'{' | b'[' | b'"' | b't' | b'f' | b'n' | b'-' | b'0'..=b'9')
        ) {
            return Err(self.cursor.fail_value_start());
        }

        Ok(JsonOffset(self.cursor.index))
    }

    /// Fails when the document continues after the value read.
    ///
    /// # Errors
    ///
    /// Returns an error for content after the value.
    pub fn verify_end(&self) -> Result<(), Error> {
        if let Some(error) = &self.encoding_error {
            return Err(error.clone());
        }

        self.cursor.verify_end()
    }

    /// # Errors
    ///
    /// Returns an error for a document without a value at the reader.
    pub fn is_null(&mut self) -> Result<bool, Error> {
        self.begin_value()?;

        Ok(self.cursor.peek() == Some(b'n'))
    }

    /// # Errors
    ///
    /// Returns an error for a value that isn't `null`.
    pub fn read_null(&mut self) -> Result<(), Error> {
        self.begin_value()?;

        if self.cursor.peek() != Some(b'n') {
            return Err(self.fail_type("null"));
        }

        self.cursor.skip_keyword("null")
    }

    /// # Errors
    ///
    /// Returns an error for a value that isn't a boolean.
    pub fn read_bool(&mut self) -> Result<bool, Error> {
        self.begin_value()?;

        match self.cursor.peek() {
            Some(b't') => self.cursor.skip_keyword("true").map(|()| true),
            Some(b'f') => self.cursor.skip_keyword("false").map(|()| false),
            _ => Err(self.fail_type("a boolean")),
        }
    }

    /// The text of a string, borrowed from the document unless it contains escapes.
    ///
    /// # Errors
    ///
    /// Returns an error for a value that isn't a string.
    pub fn read_str(&mut self) -> Result<Cow<'de, str>, Error> {
        self.begin_value()?;

        if self.cursor.peek() != Some(b'"') {
            return Err(self.fail_type("a string"));
        }

        self.read_string_token()
    }

    /// The text of a number.
    ///
    /// # Errors
    ///
    /// Returns an error for a value that isn't a number.
    pub fn read_number(&mut self) -> Result<&'de str, Error> {
        self.begin_value()?;

        if !matches!(self.cursor.peek(), Some(b'-' | b'0'..=b'9')) {
            return Err(self.fail_type("a number"));
        }

        let start = self.cursor.index;

        self.cursor.skip_number()?;

        Ok(&self.cursor.text[start..self.cursor.index])
    }

    /// Calls `read_item` for each item of an array, positioned at the item, and returns the count of items.
    ///
    /// # Errors
    ///
    /// Returns an error for a value that isn't an array, or the error of `read_item`.
    pub fn read_array(
        &mut self,
        mut read_item: impl FnMut(&mut Self) -> Result<(), Error>,
    ) -> Result<usize, Error> {
        self.begin_value()?;

        if self.cursor.peek() != Some(b'[') {
            return Err(self.fail_type("an array"));
        }

        self.cursor.enter()?;
        self.cursor.index += 1;
        self.cursor.skip_whitespace();

        if self.cursor.peek() == Some(b']') {
            self.cursor.exit(b']', "")?;

            return Ok(0);
        }

        self.path.push(PathSegment::Index(0));

        let mut count = 0;

        loop {
            self.path.advance_index(count);
            read_item(self)?;
            count += 1;

            if self.cursor.end_entry(b']', "expected `,` or `]`")? {
                break;
            }
        }

        self.path.pop();

        Ok(count)
    }

    /// Calls `read_entry` with the key of each entry of an object, positioned at the entry's value, and returns the
    /// count of entries. `read_entry` returns `false` for a key it doesn't read, whose value is skipped; a key it
    /// doesn't read twice fails.
    ///
    /// # Errors
    ///
    /// Returns an error for a value that isn't an object, a key that appears twice, or the error of `read_entry`.
    pub fn read_object(
        &mut self,
        mut read_entry: impl FnMut(&mut Self, &str) -> Result<bool, Error>,
    ) -> Result<usize, Error> {
        self.begin_value()?;

        if self.cursor.peek() != Some(b'{') {
            return Err(self.fail_type("an object"));
        }

        self.cursor.enter()?;
        self.cursor.index += 1;
        self.cursor.skip_whitespace();

        if self.cursor.peek() == Some(b'}') {
            self.cursor.exit(b'}', "")?;

            return Ok(0);
        }

        let mut count = 0;

        loop {
            self.cursor.begin_key()?;

            let key_start = self.cursor.index;
            let key = self.read_string_token()?;

            self.cursor.expect_colon()?;
            self.key_start = key_start;
            self.path.push(PathSegment::Key(key.clone()));

            if !read_entry(self, &key)? {
                self.skip()?;
            }

            self.path.pop();
            count += 1;

            if self.cursor.end_entry(b'}', "expected `,` or `}`")? {
                return Ok(count);
            }
        }
    }

    /// Reads the value of an entry into `slot`, the field of its key; an earlier entry with the key is replaced, as
    /// `JSON.parse` does.
    ///
    /// # Errors
    ///
    /// Returns an error for a value that isn't a `T` or doesn't meet `validation`.
    pub fn read_field<T: typecast_core::ValidatedDecode<crate::Json>>(
        &mut self,
        slot: &mut Option<T>,
        validation: &Validation,
    ) -> Result<(), Error> {
        *slot = Some(T::decode_with_validation(self, validation)?);

        Ok(())
    }

    /// The key of the record entry `text`, or `None` after skipping the entry's value when the text isn't a `K` and
    /// the reader skips unknown record keys.
    ///
    /// # Errors
    ///
    /// Returns an error at the key for a text that isn't a `K`, unless the reader skips unknown record keys.
    pub fn read_record_key<K: JsonKey>(&mut self, text: &str) -> Result<Option<K>, Error> {
        match K::decode_key(text) {
            Ok(key) => Ok(Some(key)),
            Err(_) if self.skips_unknown_record_keys => {
                self.skip()?;

                Ok(None)
            }
            Err(failure) => Err(self.fail_key(failure)),
        }
    }

    /// Skips the value at the reader after checking it.
    ///
    /// # Errors
    ///
    /// Returns the syntax error of a value that isn't JSON.
    pub fn skip(&mut self) -> Result<(), Error> {
        self.begin_value()?;

        self.cursor.skip_value()
    }

    /// The error of the value read last.
    pub fn fail(&self, failure: DecodeFailure) -> Error {
        self.fail_at(JsonOffset(self.value_start), failure)
    }

    /// The error of the value starting at `offset`, or the first syntax error of a document that isn't JSON.
    pub fn fail_at(&self, offset: JsonOffset, failure: DecodeFailure) -> Error {
        self.find_syntax_error().unwrap_or_else(|| Error::Decode {
            failure,
            location: self.locate(offset),
        })
    }

    /// The error of the key of the entry being read.
    pub fn fail_key(&self, failure: DecodeFailure) -> Error {
        self.fail_at(self.key_offset(), failure)
    }

    /// The offset of the key of the entry being read.
    pub fn key_offset(&self) -> JsonOffset {
        JsonOffset(self.key_start)
    }

    /// The error of the value starting at `offset` for a requirement of `validation` it doesn't meet, or the first
    /// syntax error of a document that isn't JSON.
    pub fn fail_validation(
        &self,
        offset: JsonOffset,
        error: ValidationError,
        validation: &Validation,
    ) -> Error {
        self.find_syntax_error().unwrap_or_else(|| Error::Invalid {
            description: if error.path.is_empty() {
                validation.describe(error.requirement)
            } else {
                error.requirement.to_string()
            },
            error,
            location: Some(self.locate(offset)),
        })
    }

    fn find_syntax_error(&self) -> Option<Error> {
        match &self.encoding_error {
            Some(error) => Some(error.clone()),
            None => JsonCursor::find_syntax_error(self.cursor.text),
        }
    }

    fn locate(&self, offset: JsonOffset) -> crate::error::Location {
        TextLocation::new(self.cursor.text).locate(self.path.to_string(), offset.0)
    }

    fn fail_type(&self, target: &'static str) -> Error {
        let actual = match self.cursor.peek() {
            Some(b'n') => "null",
            Some(b't' | b'f') => "a boolean",
            Some(b'"') => "a string",
            Some(b'[') => "an array",
            Some(b'{') => "an object",
            _ => "a number",
        };

        self.fail(DecodeFailure::TypeMismatch { target, actual })
    }

    /// Reads the string at the reader, borrowing its text when it contains no escapes.
    fn read_string_token(&mut self) -> Result<Cow<'de, str>, Error> {
        let start = self.cursor.index;
        let has_escape = self.cursor.skip_string()?;
        let content = &self.cursor.text[start + 1..self.cursor.index - 1];

        if !has_escape {
            return Ok(Cow::Borrowed(content));
        }

        let mut text = String::with_capacity(content.len());
        let bytes = content.as_bytes();
        let mut index = content.find('\\').unwrap_or(content.len());

        text.push_str(&content[..index]);

        while index < bytes.len() {
            let (character, length) = Self::decode_escape(&content[index..]);

            text.push(character);
            index += length;

            let run_end = content[index..]
                .find('\\')
                .map_or(content.len(), |offset| index + offset);

            text.push_str(&content[index..run_end]);
            index = run_end;
        }

        Ok(Cow::Owned(text))
    }

    /// The character of the escape at the start of `escape`, which the cursor checked, and its length.
    fn decode_escape(escape: &str) -> (char, usize) {
        let hex = |offset: usize| {
            u32::from_str_radix(&escape[offset..offset + 4], 16)
                .expect("the cursor checks the hex digits")
        };

        match escape.as_bytes()[1] {
            b'b' => ('\u{8}', 2),
            b'f' => ('\u{c}', 2),
            b'n' => ('\n', 2),
            b'r' => ('\r', 2),
            b't' => ('\t', 2),
            b'u' => {
                let high = hex(2);

                if (0xd800..0xdc00).contains(&high) {
                    let low = hex(8);
                    let character =
                        char::from_u32(0x10000 + ((high - 0xd800) << 10) + (low - 0xdc00))
                            .expect("the cursor pairs surrogates");

                    (character, 12)
                } else {
                    (
                        char::from_u32(high).expect("the cursor rejects unpaired surrogates"),
                        6,
                    )
                }
            }
            other => (char::from(other), 2),
        }
    }
}
