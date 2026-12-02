use std::convert::Infallible;

use typecast_core::{Decode, Encode};

use crate::{DecodeFailure, Error, Termbase, TermbaseReader, TermbaseWriter};

macro_rules! impl_scalar_codec {
    ($($ty:ty => $write:ident, $read:ident);* $(;)?) => {
        $(
            impl Encode<Termbase> for $ty {
                fn encode(&self, writer: &mut TermbaseWriter) -> Result<(), Error> {
                    writer.$write(*self);
                    Ok(())
                }
            }

            impl Decode<Termbase> for $ty {
                fn decode(reader: &mut TermbaseReader<'_>) -> Result<Self, Error> {
                    reader.$read()
                }
            }
        )*
    };
}

impl_scalar_codec! {
    bool => write_bool, read_bool;
    char => write_char, read_char;
    u8 => write_u8, read_u8;
    u16 => write_u16, read_u16;
    u32 => write_u32, read_u32;
    u64 => write_u64, read_u64;
    i8 => write_i8, read_i8;
    i16 => write_i16, read_i16;
    i32 => write_i32, read_i32;
    i64 => write_i64, read_i64;
    f32 => write_f32, read_f32;
    f64 => write_f64, read_f64;
}

impl Encode<Termbase> for str {
    fn encode(&self, writer: &mut TermbaseWriter) -> Result<(), Error> {
        writer.write_string(self)
    }
}

impl Encode<Termbase> for String {
    fn encode(&self, writer: &mut TermbaseWriter) -> Result<(), Error> {
        writer.write_string(self)
    }
}

impl Decode<Termbase> for String {
    fn decode(reader: &mut TermbaseReader<'_>) -> Result<Self, Error> {
        reader.read_string()
    }
}

impl Encode<Termbase> for Infallible {
    fn encode(&self, _writer: &mut TermbaseWriter) -> Result<(), Error> {
        match *self {}
    }
}

impl Decode<Termbase> for Infallible {
    fn decode(_reader: &mut TermbaseReader<'_>) -> Result<Self, Error> {
        Err(Error::Decode(DecodeFailure::Uninhabited))
    }
}

impl Encode<Termbase> for () {
    fn encode(&self, _writer: &mut TermbaseWriter) -> Result<(), Error> {
        Ok(())
    }
}

impl Decode<Termbase> for () {
    fn decode(_reader: &mut TermbaseReader<'_>) -> Result<Self, Error> {
        Ok(())
    }
}
