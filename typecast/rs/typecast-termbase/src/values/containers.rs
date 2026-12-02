use std::borrow::Cow;
use std::collections::BTreeMap;

use typecast_core::{Decode, Encode};

use crate::{Error, Termbase, TermbaseReader, TermbaseWriter};

impl<T: Encode<Termbase>> Encode<Termbase> for Option<T> {
    fn encode(&self, writer: &mut TermbaseWriter) -> Result<(), Error> {
        match self {
            None => {
                writer.write_bool(false);

                Ok(())
            }
            Some(value) => {
                writer.write_bool(true);

                value.encode(writer)
            }
        }
    }
}

impl<T: Decode<Termbase>> Decode<Termbase> for Option<T> {
    fn decode(reader: &mut TermbaseReader<'_>) -> Result<Self, Error> {
        if reader.read_bool()? {
            <T as Decode<Termbase>>::decode(reader).map(Some)
        } else {
            Ok(None)
        }
    }
}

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
        let (length, capacity) = reader.read_length_and_capacity()?;
        let mut items = Vec::with_capacity(capacity);

        for _ in 0..length {
            items.push(<T as Decode<Termbase>>::decode(reader)?);
        }

        Ok(items)
    }
}

impl<K: Encode<Termbase>, V: Encode<Termbase>> Encode<Termbase> for BTreeMap<K, V> {
    fn encode(&self, writer: &mut TermbaseWriter) -> Result<(), Error> {
        writer.write_length(self.len())?;

        self.iter().try_for_each(|(key, value)| {
            key.encode(writer)?;

            value.encode(writer)
        })
    }
}

impl<K: Decode<Termbase> + Ord, V: Decode<Termbase>> Decode<Termbase> for BTreeMap<K, V> {
    fn decode(reader: &mut TermbaseReader<'_>) -> Result<Self, Error> {
        let (length, _) = reader.read_length_and_capacity()?;
        let mut entries = BTreeMap::new();

        for _ in 0..length {
            let key = <K as Decode<Termbase>>::decode(reader)?;

            entries.insert(key, <V as Decode<Termbase>>::decode(reader)?);
        }

        Ok(entries)
    }
}

impl<B: Encode<Termbase> + ToOwned + ?Sized> Encode<Termbase> for Cow<'_, B> {
    fn encode(&self, writer: &mut TermbaseWriter) -> Result<(), Error> {
        self.as_ref().encode(writer)
    }
}

impl<B: ToOwned + ?Sized> Decode<Termbase> for Cow<'_, B>
where
    B::Owned: Decode<Termbase>,
{
    fn decode(reader: &mut TermbaseReader<'_>) -> Result<Self, Error> {
        <B::Owned as Decode<Termbase>>::decode(reader).map(Cow::Owned)
    }
}
