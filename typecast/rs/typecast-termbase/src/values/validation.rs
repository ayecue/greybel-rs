use std::borrow::Cow;
use std::collections::BTreeMap;

use typecast_core::{Decode, ValidatedDecode};
use typedef_core::{Bytes, Fixed32, Fixed64, Validatable, Validation};

use crate::{Error, Termbase, TermbaseReader};

macro_rules! impl_decode_with_validation {
    ($($ty:ty),*) => {
        $(
            impl ValidatedDecode<Termbase> for $ty {
                fn decode_with_validation(reader: &mut TermbaseReader<'_>, validation: &Validation) -> Result<Self, Error> {
                    let value = <Self as Decode<Termbase>>::decode(reader)?;
                    if reader.validates() {
                        value.validate(validation)?;
                    }
                    Ok(value)
                }
            }
        )*
    };
}

impl_decode_with_validation!(
    u8, u16, u32, u64, i8, i16, i32, i64, Fixed32, Fixed64, f32, f64
);

macro_rules! impl_decode_without_validation {
    ($($ty:ty),*) => {
        $(
            impl ValidatedDecode<Termbase> for $ty {
                fn decode_with_validation(reader: &mut TermbaseReader<'_>, _: &Validation) -> Result<Self, Error> {
                    <Self as Decode<Termbase>>::decode(reader)
                }
            }
        )*
    };
}

impl_decode_without_validation!(bool, char, (), std::convert::Infallible);

impl ValidatedDecode<Termbase> for String {
    fn decode_with_validation(
        reader: &mut TermbaseReader<'_>,
        validation: &Validation,
    ) -> Result<Self, Error> {
        let value = <Self as Decode<Termbase>>::decode(reader)?;

        if reader.validates() {
            value.validate(validation)?;
        }

        Ok(value)
    }
}

impl ValidatedDecode<Termbase> for Bytes {
    fn decode_with_validation(
        reader: &mut TermbaseReader<'_>,
        validation: &Validation,
    ) -> Result<Self, Error> {
        let value = <Self as Decode<Termbase>>::decode(reader)?;

        if reader.validates() {
            value.validate(validation)?;
        }

        Ok(value)
    }
}

impl<T: ValidatedDecode<Termbase>> ValidatedDecode<Termbase> for Option<T> {
    fn decode_with_validation(
        reader: &mut TermbaseReader<'_>,
        validation: &Validation,
    ) -> Result<Self, Error> {
        if reader.read_bool()? {
            T::decode_with_validation(reader, validation).map(Some)
        } else {
            Ok(None)
        }
    }
}

impl<T: ValidatedDecode<Termbase>> ValidatedDecode<Termbase> for Vec<T> {
    fn decode_with_validation(
        reader: &mut TermbaseReader<'_>,
        validation: &Validation,
    ) -> Result<Self, Error> {
        if !reader.validates() {
            return <Self as Decode<Termbase>>::decode(reader);
        }

        let (length, capacity) = reader.read_length_and_capacity()?;

        validation.verify_length(length)?;

        let item = validation.item();
        let mut items = Vec::with_capacity(capacity);

        for index in 0..length {
            items.push(
                T::decode_with_validation(reader, item)
                    .map_err(|error| error.prepend_field_position(index))?,
            );
        }

        Ok(items)
    }
}

impl<K: ValidatedDecode<Termbase> + Ord, V: ValidatedDecode<Termbase>> ValidatedDecode<Termbase>
    for BTreeMap<K, V>
{
    fn decode_with_validation(
        reader: &mut TermbaseReader<'_>,
        validation: &Validation,
    ) -> Result<Self, Error> {
        if !reader.validates() {
            return <Self as Decode<Termbase>>::decode(reader);
        }

        let (length, _) = reader.read_length_and_capacity()?;

        validation.verify_length(length)?;

        let (key_validation, value_validation) = (validation.key(), validation.value());
        let mut entries = BTreeMap::new();

        for index in 0..length {
            let key = K::decode_with_validation(reader, key_validation)
                .map_err(|error| error.prepend_field_position(index))?;
            let value = V::decode_with_validation(reader, value_validation)
                .map_err(|error| error.prepend_field_position(index))?;

            entries.insert(key, value);
        }

        Ok(entries)
    }
}

impl<B: ToOwned + ?Sized> ValidatedDecode<Termbase> for Cow<'_, B>
where
    B::Owned: ValidatedDecode<Termbase>,
{
    fn decode_with_validation(
        reader: &mut TermbaseReader<'_>,
        validation: &Validation,
    ) -> Result<Self, Error> {
        B::Owned::decode_with_validation(reader, validation).map(Cow::Owned)
    }
}
