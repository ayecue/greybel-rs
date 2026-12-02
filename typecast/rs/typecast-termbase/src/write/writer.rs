use typecast_core::NEWEST_MINOR;

use crate::{EncodeFailure, Error, Unit};

#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct TermbaseWriter {
    text: String,
    minor: u16,
}

impl Default for TermbaseWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl TermbaseWriter {
    #[must_use]
    pub fn new() -> Self {
        Self::from_text(String::new())
    }

    #[must_use]
    pub fn from_text(text: String) -> Self {
        Self {
            text,
            minor: NEWEST_MINOR,
        }
    }

    #[must_use]
    pub fn minor(&self) -> u16 {
        self.minor
    }

    pub fn set_minor(&mut self, minor: u16) {
        self.minor = minor;
    }

    /// Restores the writer's minor after `write`.
    pub fn write_at_minor<T>(
        &mut self,
        minor: u16,
        write: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let importer_minor = std::mem::replace(&mut self.minor, minor);
        let result = write(self);

        self.minor = importer_minor;

        result
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn into_text(self) -> String {
        self.text
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn clear(&mut self) {
        self.text.clear();
    }

    #[inline]
    pub fn write_unit(&mut self, value: u16) {
        self.text.push(Unit::to_char(value));
    }

    fn write_byte(&mut self, value: u8) {
        self.write_unit(u16::from(value));
    }

    /// Flag units of 15 presence and Boolean bits each.
    pub fn write_flags(&mut self, flags: &[u16]) {
        for unit in flags {
            self.write_unit(*unit);
        }
    }

    /// Bytes: their count, then one unit per byte.
    pub fn write_bytes(&mut self, value: &[u8]) -> Result<(), Error> {
        self.write_length(value.len())?;

        for byte in value {
            self.write_byte(*byte);
        }

        Ok(())
    }

    pub fn write_bool(&mut self, value: bool) {
        self.write_unit(u16::from(value));
    }

    #[inline]
    pub fn write_varuint(&mut self, mut value: u64) {
        while value > u64::from(Unit::PAYLOAD) {
            self.write_unit(Self::to_payload(value) | Unit::CONTINUATION);
            value >>= Unit::PAYLOAD_BITS;
        }

        self.write_unit(Self::to_payload(value));
    }

    pub fn write_varint(&mut self, value: i64) {
        self.write_varuint(Unit::zigzag(value));
    }

    pub fn write_length(&mut self, length: usize) -> Result<(), Error> {
        let length =
            u32::try_from(length).map_err(|_| Error::Encode(EncodeFailure::LengthOverflow))?;

        self.write_varuint(u64::from(length));

        Ok(())
    }

    /// A string: its length in UTF-16 units, then its text.
    pub fn write_string(&mut self, value: &str) -> Result<(), Error> {
        self.write_length(value.encode_utf16().count())?;
        self.text.push_str(value);

        Ok(())
    }

    pub fn write_char(&mut self, value: char) {
        self.write_varuint(u64::from(u32::from(value)));
    }

    pub fn write_u8(&mut self, value: u8) {
        self.write_byte(value);
    }

    pub fn write_i8(&mut self, value: i8) {
        self.write_byte(value.to_le_bytes()[0]);
    }

    pub fn write_u16(&mut self, value: u16) {
        self.write_varuint(u64::from(value));
    }

    pub fn write_u32(&mut self, value: u32) {
        self.write_varuint(u64::from(value));
    }

    pub fn write_u64(&mut self, value: u64) {
        self.write_varuint(value);
    }

    pub fn write_i16(&mut self, value: i16) {
        self.write_varint(i64::from(value));
    }

    pub fn write_i32(&mut self, value: i32) {
        self.write_varint(i64::from(value));
    }

    pub fn write_i64(&mut self, value: i64) {
        self.write_varint(value);
    }

    pub fn write_f32(&mut self, value: f32) {
        self.write_fixed32(value.to_bits());
    }

    pub fn write_f64(&mut self, value: f64) {
        self.write_fixed64(value.to_bits());
    }

    pub fn write_fixed32(&mut self, value: u32) {
        self.write_bits(u64::from(value), 32);
    }

    pub fn write_fixed64(&mut self, value: u64) {
        self.write_bits(value, 64);
    }

    /// `bits` bits in 15-bit units, low first.
    fn write_bits(&mut self, value: u64, bits: u32) {
        let mut shift = 0;

        while shift < bits {
            let width = Unit::BITS.min(bits - shift);
            let mask = (1_u64 << width) - 1;

            self.write_unit(
                u16::try_from((value >> shift) & mask).expect("a unit carries 15 bits"),
            );
            shift += width;
        }
    }

    fn to_payload(value: u64) -> u16 {
        u16::try_from(value & u64::from(Unit::PAYLOAD)).expect("a payload carries 14 bits")
    }
}
