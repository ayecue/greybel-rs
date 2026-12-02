use std::collections::BTreeMap;
use std::convert::Infallible;

use typecast_core::{BorrowDecode, Decode, ValidatedDecode};
use typedef_core::{Fixed32, Fixed64, Validatable, Validation};

use crate::{Error, Termbase, TermbaseReader};

macro_rules! impl_borrow_decode_via_decode {
    ($($ty:ty),*) => {
        $(
            impl<'de> BorrowDecode<'de, Termbase> for $ty {
                fn decode_ref(reader: &mut TermbaseReader<'de>) -> Result<Self, Error> {
                    <Self as Decode<Termbase>>::decode(reader)
                }

                fn decode_ref_with_validation(
                    reader: &mut TermbaseReader<'de>,
                    validation: &Validation,
                ) -> Result<Self, Error> {
                    <Self as ValidatedDecode<Termbase>>::decode_with_validation(reader, validation)
                }
            }
        )*
    };
}

impl_borrow_decode_via_decode!(
    bool,
    char,
    u8,
    u16,
    u32,
    u64,
    i8,
    i16,
    i32,
    i64,
    f32,
    f64,
    Fixed32,
    Fixed64,
    (),
    Infallible
);

impl<'de> BorrowDecode<'de, Termbase> for &'de str {
    fn decode_ref(reader: &mut TermbaseReader<'de>) -> Result<Self, Error> {
        reader.read_str()
    }

    fn decode_ref_with_validation(
        reader: &mut TermbaseReader<'de>,
        validation: &Validation,
    ) -> Result<Self, Error> {
        let value = reader.read_str()?;

        if reader.validates() {
            value.validate(validation)?;
        }

        Ok(value)
    }
}

impl<'de, T: BorrowDecode<'de, Termbase>> BorrowDecode<'de, Termbase> for Option<T> {
    fn decode_ref(reader: &mut TermbaseReader<'de>) -> Result<Self, Error> {
        if reader.read_bool()? {
            T::decode_ref(reader).map(Some)
        } else {
            Ok(None)
        }
    }

    fn decode_ref_with_validation(
        reader: &mut TermbaseReader<'de>,
        validation: &Validation,
    ) -> Result<Self, Error> {
        if reader.read_bool()? {
            T::decode_ref_with_validation(reader, validation).map(Some)
        } else {
            Ok(None)
        }
    }
}

impl<'de, T: BorrowDecode<'de, Termbase>> BorrowDecode<'de, Termbase> for Vec<T> {
    fn decode_ref(reader: &mut TermbaseReader<'de>) -> Result<Self, Error> {
        let (length, capacity) = reader.read_length_and_capacity()?;
        let mut items = Vec::with_capacity(capacity);

        for _ in 0..length {
            items.push(T::decode_ref(reader)?);
        }

        Ok(items)
    }

    fn decode_ref_with_validation(
        reader: &mut TermbaseReader<'de>,
        validation: &Validation,
    ) -> Result<Self, Error> {
        if !reader.validates() {
            return Self::decode_ref(reader);
        }

        let (length, capacity) = reader.read_length_and_capacity()?;

        validation.verify_length(length)?;

        let item = validation.item();
        let mut items = Vec::with_capacity(capacity);

        for index in 0..length {
            items.push(
                T::decode_ref_with_validation(reader, item)
                    .map_err(|error| error.prepend_field_position(index))?,
            );
        }

        Ok(items)
    }
}

impl<'de, K: BorrowDecode<'de, Termbase> + Ord, V: BorrowDecode<'de, Termbase>>
    BorrowDecode<'de, Termbase> for BTreeMap<K, V>
{
    fn decode_ref(reader: &mut TermbaseReader<'de>) -> Result<Self, Error> {
        let (length, _) = reader.read_length_and_capacity()?;
        let mut entries = BTreeMap::new();

        for _ in 0..length {
            let key = K::decode_ref(reader)?;

            entries.insert(key, V::decode_ref(reader)?);
        }

        Ok(entries)
    }

    fn decode_ref_with_validation(
        reader: &mut TermbaseReader<'de>,
        validation: &Validation,
    ) -> Result<Self, Error> {
        if !reader.validates() {
            return Self::decode_ref(reader);
        }

        let (length, _) = reader.read_length_and_capacity()?;

        validation.verify_length(length)?;

        let (key_validation, value_validation) = (validation.key(), validation.value());
        let mut entries = BTreeMap::new();

        for index in 0..length {
            let key = K::decode_ref_with_validation(reader, key_validation)
                .map_err(|error| error.prepend_field_position(index))?;
            let value = V::decode_ref_with_validation(reader, value_validation)
                .map_err(|error| error.prepend_field_position(index))?;

            entries.insert(key, value);
        }

        Ok(entries)
    }
}
