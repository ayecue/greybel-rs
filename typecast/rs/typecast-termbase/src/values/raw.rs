use typecast_core::{Decode, Encode};
use typedef_core::{Bytes, Fixed32, Fixed64};

use crate::{Error, Termbase, TermbaseReader, TermbaseWriter};

impl Encode<Termbase> for Fixed32 {
    fn encode(&self, writer: &mut TermbaseWriter) -> Result<(), Error> {
        writer.write_fixed32(self.0);

        Ok(())
    }
}

impl Decode<Termbase> for Fixed32 {
    fn decode(reader: &mut TermbaseReader<'_>) -> Result<Self, Error> {
        reader.read_fixed32().map(Self)
    }
}

impl Encode<Termbase> for Fixed64 {
    fn encode(&self, writer: &mut TermbaseWriter) -> Result<(), Error> {
        writer.write_fixed64(self.0);

        Ok(())
    }
}

impl Decode<Termbase> for Fixed64 {
    fn decode(reader: &mut TermbaseReader<'_>) -> Result<Self, Error> {
        reader.read_fixed64().map(Self)
    }
}

impl Encode<Termbase> for Bytes {
    fn encode(&self, writer: &mut TermbaseWriter) -> Result<(), Error> {
        writer.write_bytes(&self.0)
    }
}

impl Decode<Termbase> for Bytes {
    fn decode(reader: &mut TermbaseReader<'_>) -> Result<Self, Error> {
        reader.read_bytes().map(Self::from)
    }
}
