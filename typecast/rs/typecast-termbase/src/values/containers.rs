use typecast_core::{Decode, Encode};

use crate::{Error, Termbase, TermbaseReader, TermbaseWriter};

impl<T: Encode<Termbase>> Encode<Termbase> for [T] {
    fn encode(&self, writer: &mut TermbaseWriter) -> Result<(), Error> {
        writer.write_length(self.len())?;

        self.iter().try_for_each(|item| item.encode(writer))
    }
}

impl<T: Encode<Termbase>> Encode<Termbase> for Vec<T> {
    fn encode(&self, writer: &mut TermbaseWriter) -> Result<(), Error> {
        self.as_slice().encode(writer)
    }
}

impl<T: Decode<Termbase>> Decode<Termbase> for Vec<T> {
    fn decode(reader: &mut TermbaseReader<'_>) -> Result<Self, Error> {
        let count = reader.read_length()?;
        let mut items = Vec::with_capacity(count.min(reader.unread_values()));

        for index in 0..count {
            reader.enter_item(index);
            items.push(<T as Decode<Termbase>>::decode(reader)?);
            reader.exit();
        }

        Ok(items)
    }
}
