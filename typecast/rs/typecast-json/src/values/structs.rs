use crate::{Error, JsonOffset, JsonReader, JsonWriter};

/// The fields of a struct, written into and read from an object that may contain other fields too: the struct's own
/// object, or the object of a struct with a `flatten` field of it.
pub trait JsonStruct: Sized {
    /// The values of the fields read so far.
    type FieldTable: Default;

    /// # Errors
    ///
    /// Returns an error when a field can't be encoded.
    fn encode_fields(&self, writer: &mut JsonWriter) -> Result<(), Error>;

    /// Reads the value of the entry `key` into `fields`, or returns `false` when `key` isn't a field.
    ///
    /// # Errors
    ///
    /// Returns an error for a field read twice or a value that isn't a value of its field.
    fn decode_field(
        fields: &mut Self::FieldTable,
        key: &str,
        reader: &mut JsonReader<'_>,
    ) -> Result<bool, Error>;

    /// The struct of `fields`, with the default of each absent field.
    ///
    /// # Errors
    ///
    /// Returns an error at `object`, the object of the fields, for an absent required field.
    fn finish_fields(
        fields: Self::FieldTable,
        reader: &JsonReader<'_>,
        object: JsonOffset,
    ) -> Result<Self, Error>;
}
