use typecast_core::NEWEST_MINOR;

use crate::{DecodeFailure, Error, Unit};

const U64_BITS: u32 = u64::BITS;

#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct TermbaseReader<'a> {
    text: &'a str,
    /// Byte offset into `text`.
    position: usize,
    minor: u16,
    validates: bool,
    failure: Option<DecodeFailure>,
}

impl<'a> TermbaseReader<'a> {
    #[must_use]
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            position: 0,
            minor: NEWEST_MINOR,
            validates: false,
            failure: None,
        }
    }

    /// A reader whose every read fails, for input that isn't text.
    #[must_use]
    pub fn from_failure(failure: DecodeFailure) -> Self {
        Self {
            failure: Some(failure),
            ..Self::new("")
        }
    }

    #[must_use]
    pub fn with_validation(mut self, validates: bool) -> Self {
        self.validates = validates;

        self
    }

    #[must_use]
    pub fn validates(&self) -> bool {
        self.validates
    }

    #[must_use]
    pub fn with_minor(mut self, minor: u16) -> Self {
        self.minor = minor;

        self
    }

    #[must_use]
    pub fn minor(&self) -> u16 {
        self.minor
    }

    /// Restores the reader's minor after `read`.
    pub fn read_at_minor<T>(
        &mut self,
        minor: u16,
        read: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let importer_minor = std::mem::replace(&mut self.minor, minor);
        let result = read(self);

        self.minor = importer_minor;

        result
    }

    /// Byte offset into the text.
    #[must_use]
    pub fn position(&self) -> usize {
        self.position
    }

    /// Unread bytes of the text, at least the number of unread units.
    #[must_use]
    pub fn unread_len(&self) -> usize {
        self.text.len() - self.position
    }

    pub fn verify_end(&self) -> Result<(), Error> {
        self.verify_text()?;

        if self.unread_len() == 0 {
            Ok(())
        } else {
            Err(Self::create_error(DecodeFailure::InputRemainder))
        }
    }

    #[inline]
    pub fn read_unit(&mut self) -> Result<u16, Error> {
        self.verify_text()?;

        let character = self.text[self.position..]
            .chars()
            .next()
            .ok_or_else(|| Self::create_error(DecodeFailure::InputEnd))?;
        let unit = Unit::from_char(character)
            .ok_or_else(|| Self::create_error(DecodeFailure::InvalidCharacter))?;

        self.position += character.len_utf8();

        Ok(unit)
    }

    /// A unit of byte size.
    fn read_byte(&mut self) -> Result<u8, Error> {
        u8::try_from(self.read_unit()?)
            .map_err(|_| Self::create_error(DecodeFailure::IntegerOverflow))
    }

    /// A flag unit of 15 presence and Boolean bits; `mask` has the bits the unit may set.
    pub fn read_flags(&mut self, mask: u16) -> Result<u16, Error> {
        let flags = self.read_unit()?;

        if flags & !mask == 0 {
            Ok(flags)
        } else {
            Err(Self::create_error(DecodeFailure::InvalidFlags))
        }
    }

    pub fn read_bool(&mut self) -> Result<bool, Error> {
        match self.read_unit()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Self::create_error(DecodeFailure::InvalidBoolean)),
        }
    }

    #[inline]
    pub fn read_varuint(&mut self) -> Result<u64, Error> {
        let mut value = 0_u64;
        let mut shift = 0;

        loop {
            let unit = self.read_unit()?;
            let part = u64::from(unit & Unit::PAYLOAD);

            if shift >= U64_BITS || (part << shift) >> shift != part {
                return Err(Self::create_error(DecodeFailure::IntegerOverflow));
            }

            value |= part << shift;
            if unit & Unit::CONTINUATION == 0 {
                return Ok(value);
            }

            shift += Unit::PAYLOAD_BITS;
        }
    }

    pub fn read_varint(&mut self) -> Result<i64, Error> {
        Ok(Unit::unzigzag(self.read_varuint()?))
    }

    pub fn read_length(&mut self) -> Result<usize, Error> {
        let length = u32::try_from(self.read_varuint()?)
            .map_err(|_| Self::create_error(DecodeFailure::IntegerOverflow))?;

        usize::try_from(length).map_err(|_| Self::create_error(DecodeFailure::IntegerOverflow))
    }

    /// The length and a capacity no larger than the unread text can contain.
    pub fn read_length_and_capacity(&mut self) -> Result<(usize, usize), Error> {
        let length = self.read_length()?;

        Ok((length, length.min(self.unread_len())))
    }

    /// A string: its length in UTF-16 units, then its text.
    pub fn read_str(&mut self) -> Result<&'a str, Error> {
        let length = self.read_length()?;

        self.take_text(length)
    }

    pub fn read_string(&mut self) -> Result<String, Error> {
        self.read_str().map(str::to_owned)
    }

    /// The next `length` UTF-16 units of text, unchanged.
    pub fn take_text(&mut self, length: usize) -> Result<&'a str, Error> {
        self.verify_text()?;

        let start = self.position;
        let mut units = 0;

        for character in self.text[start..].chars() {
            if units == length {
                break;
            }

            units += character.len_utf16();
            self.position += character.len_utf8();
        }

        match units.cmp(&length) {
            std::cmp::Ordering::Equal => Ok(&self.text[start..self.position]),
            std::cmp::Ordering::Less => Err(Self::create_error(DecodeFailure::InputEnd)),
            std::cmp::Ordering::Greater => Err(Self::create_error(DecodeFailure::InvalidCharacter)),
        }
    }

    pub fn read_char(&mut self) -> Result<char, Error> {
        let code = u32::try_from(self.read_varuint()?)
            .map_err(|_| Self::create_error(DecodeFailure::InvalidCharacter))?;

        char::from_u32(code).ok_or_else(|| Self::create_error(DecodeFailure::InvalidCharacter))
    }

    pub fn read_u8(&mut self) -> Result<u8, Error> {
        self.read_byte()
    }

    pub fn read_i8(&mut self) -> Result<i8, Error> {
        Ok(i8::from_le_bytes([self.read_byte()?]))
    }

    pub fn read_u16(&mut self) -> Result<u16, Error> {
        u16::try_from(self.read_varuint()?)
            .map_err(|_| Self::create_error(DecodeFailure::IntegerOverflow))
    }

    pub fn read_u32(&mut self) -> Result<u32, Error> {
        u32::try_from(self.read_varuint()?)
            .map_err(|_| Self::create_error(DecodeFailure::IntegerOverflow))
    }

    pub fn read_u64(&mut self) -> Result<u64, Error> {
        self.read_varuint()
    }

    pub fn read_i16(&mut self) -> Result<i16, Error> {
        i16::try_from(self.read_varint()?)
            .map_err(|_| Self::create_error(DecodeFailure::IntegerOverflow))
    }

    pub fn read_i32(&mut self) -> Result<i32, Error> {
        i32::try_from(self.read_varint()?)
            .map_err(|_| Self::create_error(DecodeFailure::IntegerOverflow))
    }

    pub fn read_i64(&mut self) -> Result<i64, Error> {
        self.read_varint()
    }

    pub fn read_f32(&mut self) -> Result<f32, Error> {
        self.read_fixed32().map(f32::from_bits)
    }

    pub fn read_f64(&mut self) -> Result<f64, Error> {
        self.read_fixed64().map(f64::from_bits)
    }

    pub fn read_fixed32(&mut self) -> Result<u32, Error> {
        let bits = self.read_bits(32)?;

        u32::try_from(bits).map_err(|_| Self::create_error(DecodeFailure::IntegerOverflow))
    }

    pub fn read_fixed64(&mut self) -> Result<u64, Error> {
        self.read_bits(64)
    }

    /// Bytes: their count, then one unit per byte.
    pub fn read_bytes(&mut self) -> Result<Vec<u8>, Error> {
        let (length, capacity) = self.read_length_and_capacity()?;
        let mut bytes = Vec::with_capacity(capacity);

        for _ in 0..length {
            bytes.push(self.read_byte()?);
        }

        Ok(bytes)
    }

    /// `bits` bits in 15-bit units, low first; the last unit carries the remaining bits.
    fn read_bits(&mut self, bits: u32) -> Result<u64, Error> {
        let mut value = 0_u64;
        let mut shift = 0;

        while shift < bits {
            let width = Unit::BITS.min(bits - shift);
            let unit = u64::from(self.read_unit()?);

            if unit >> width != 0 {
                return Err(Self::create_error(DecodeFailure::IntegerOverflow));
            }

            value |= unit << shift;
            shift += width;
        }

        Ok(value)
    }

    fn verify_text(&self) -> Result<(), Error> {
        self.failure
            .clone()
            .map_or(Ok(()), |failure| Err(Self::create_error(failure)))
    }

    fn create_error(failure: DecodeFailure) -> Error {
        Error::Decode(failure)
    }
}
