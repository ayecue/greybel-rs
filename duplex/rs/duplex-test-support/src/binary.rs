use std::fmt::Write;

use typecast_binary::{Binary, BinaryReader, BinaryWriter, Error};
use typecast_core::{Decode, Encode};

pub fn encode_bytes<T: Encode<Binary> + ?Sized>(value: &T) -> Vec<u8> {
    encode(value, BinaryWriter::new())
}

pub fn encode_bytes_at_minor<T: Encode<Binary> + ?Sized>(value: &T, minor: u16) -> Vec<u8> {
    let mut writer = BinaryWriter::new();

    writer.set_minor(minor);

    encode(value, writer)
}

fn encode<T: Encode<Binary> + ?Sized>(value: &T, mut writer: BinaryWriter) -> Vec<u8> {
    value.encode(&mut writer).expect("the test value encodes");

    writer.into_bytes()
}

pub fn decode<T: Decode<Binary>>(bytes: &[u8]) -> Result<T, Error> {
    let mut reader = BinaryReader::new(bytes);
    let value = T::decode(&mut reader)?;

    reader.verify_end()?;

    Ok(value)
}

#[must_use]
pub fn format_hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");

        hex
    })
}

#[must_use]
pub fn parse_hex(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|offset| u8::from_str_radix(&hex[offset..offset + 2], 16).expect("hexadecimal"))
        .collect()
}
