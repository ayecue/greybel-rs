pub(crate) mod error;

use typedef_core::{Validatable, Validation};

use crate::CodecError;

/// The newest minor version, which writers use unless an older one is negotiated.
pub const NEWEST_MINOR: u16 = u16::MAX;

/// A raw form of typedef values, such as binary or JSON, and the writer and reader of it.
pub trait Codec: Sized + 'static {
    type Writer;
    type Reader<'de>;
    type Error: CodecError;

    /// A writer that appends to `bytes`, writing the values of `minor`.
    fn create_writer(bytes: Vec<u8>, minor: u16) -> Self::Writer;

    fn into_bytes(writer: Self::Writer) -> Vec<u8>;

    /// A reader of values written as `minor`, checking their requirements when `validates`.
    fn create_reader(bytes: &[u8], minor: u16, validates: bool) -> Self::Reader<'_>;

    /// # Errors
    ///
    /// Returns an error when the reader has unread input.
    fn verify_end(reader: &Self::Reader<'_>) -> Result<(), Self::Error>;

    /// # Errors
    ///
    /// Returns the errors of encoding `value`.
    fn to_bytes<T: Encode<Self> + ?Sized>(value: &T) -> Result<Vec<u8>, Self::Error> {
        let mut writer = Self::create_writer(Vec::new(), NEWEST_MINOR);

        value.encode(&mut writer)?;

        Ok(Self::into_bytes(writer))
    }

    /// # Errors
    ///
    /// Returns the errors of decoding a `T` or unread input.
    fn from_bytes<T: Decode<Self>>(bytes: &[u8]) -> Result<T, Self::Error> {
        let mut reader = Self::create_reader(bytes, NEWEST_MINOR, false);
        let value = T::decode(&mut reader)?;

        Self::verify_end(&reader)?;

        Ok(value)
    }
}

pub trait Encode<C: Codec> {
    /// # Errors
    ///
    /// Returns an error when the value can't be written, such as a variant newer than the writer's minor.
    fn encode(&self, writer: &mut C::Writer) -> Result<(), C::Error>;
}

pub trait Decode<C: Codec>: Sized {
    /// # Errors
    ///
    /// Returns an error for input that isn't a value of the type.
    fn decode(reader: &mut C::Reader<'_>) -> Result<Self, C::Error>;
}

/// Decoding that borrows strings and bytes from the input.
pub trait BorrowDecode<'de, C: Codec>: Sized {
    /// # Errors
    ///
    /// Returns an error for input that isn't a value of the type.
    fn decode_ref(reader: &mut C::Reader<'de>) -> Result<Self, C::Error>;

    /// # Errors
    ///
    /// Returns an error for input that isn't a value of the type or, when the reader validates, a value that doesn't
    /// meet `validation`.
    fn decode_ref_with_validation(
        reader: &mut C::Reader<'de>,
        validation: &Validation,
    ) -> Result<Self, C::Error>;
}

pub trait ValidatedEncode<C: Codec>: Encode<C> + Validatable {}

impl<C: Codec, T: Encode<C> + Validatable + ?Sized> ValidatedEncode<C> for T {}

pub trait ValidatedDecode<C: Codec>: Decode<C> {
    /// # Errors
    ///
    /// Returns an error for input that isn't a value of the type or, when the reader validates, a value that doesn't
    /// meet `validation`.
    fn decode_with_validation(
        reader: &mut C::Reader<'_>,
        validation: &Validation,
    ) -> Result<Self, C::Error>;
}

impl<C: Codec, T: Encode<C> + ?Sized> Encode<C> for &T {
    fn encode(&self, writer: &mut C::Writer) -> Result<(), C::Error> {
        (**self).encode(writer)
    }
}

impl<C: Codec, T: Encode<C> + ?Sized> Encode<C> for Box<T> {
    fn encode(&self, writer: &mut C::Writer) -> Result<(), C::Error> {
        (**self).encode(writer)
    }
}
