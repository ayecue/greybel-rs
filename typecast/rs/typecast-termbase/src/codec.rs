use typecast_core::Codec;

use crate::{DecodeFailure, Error, TermbaseReader, TermbaseWriter};

/// Typedef values as 15-bit characters in the binary codec's layout.
pub struct Termbase;

impl Codec for Termbase {
    type Error = Error;
    type Reader<'de> = TermbaseReader<'de>;
    type Writer = TermbaseWriter;

    fn create_writer(bytes: Vec<u8>, minor: u16) -> TermbaseWriter {
        let mut writer = TermbaseWriter::from_text(String::from_utf8(bytes).unwrap_or_default());

        writer.set_minor(minor);

        writer
    }

    fn into_bytes(writer: TermbaseWriter) -> Vec<u8> {
        writer.into_text().into_bytes()
    }

    fn create_reader(bytes: &[u8], minor: u16, validates: bool) -> TermbaseReader<'_> {
        str::from_utf8(bytes)
            .map_or_else(
                |_| TermbaseReader::from_failure(DecodeFailure::InvalidUtf8),
                TermbaseReader::new,
            )
            .with_minor(minor)
            .with_validation(validates)
    }

    fn verify_end(reader: &TermbaseReader<'_>) -> Result<(), Error> {
        reader.verify_end()
    }
}
