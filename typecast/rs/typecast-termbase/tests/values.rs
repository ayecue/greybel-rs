use std::collections::BTreeMap;

use typecast_termbase::{DecodeFailure, Error, TermbaseReader, TermbaseWriter, Unit};

use crate::support::values::{create_text, decode, encode};

#[test]
fn should_write_values_below_16384_as_one_character() {
    assert_eq!(encode(&0_u32), "\u{4000}");
    assert_eq!(encode(&16_383_u32), "\u{7fff}");
    assert_eq!(encode(&320_u16), create_text(&[320]));
}

#[test]
fn should_continue_larger_values_in_14_bit_groups_low_first() {
    assert_eq!(encode(&16_384_u32), create_text(&[0x4000, 1]));
    assert_eq!(encode(&u64::MAX).chars().count(), 5);
    assert_eq!(decode::<u64>(&encode(&u64::MAX)), Ok(u64::MAX));
}

#[test]
fn should_zigzag_signed_integers() {
    let encodings = [-1_i32, 1, -8192, 8191].map(|value| encode(&value));

    assert_eq!(
        encodings,
        [
            create_text(&[1]),
            create_text(&[2]),
            create_text(&[16_383]),
            create_text(&[16_382])
        ]
    );
}

#[test]
fn should_keep_the_text_of_a_string_after_its_utf16_length() {
    let text = "a;b\u{1b}\u{7}\u{1f600}";

    assert_eq!(encode(text), format!("{}{text}", create_text(&[7])));
    assert_eq!(decode::<String>(&encode(text)), Ok(text.to_owned()));
}

#[test]
fn should_write_floats_as_their_bits_in_15_bit_units() {
    assert_eq!(encode(&1.5_f32).chars().count(), 3);
    assert_eq!(encode(&-0.1_f64).chars().count(), 5);
    assert_eq!(decode::<f32>(&encode(&1.5_f32)), Ok(1.5));
    assert_eq!(decode::<f64>(&encode(&-0.1_f64)), Ok(-0.1));
}

#[test]
fn should_write_lists_maps_and_options_as_the_binary_codec_does() {
    let pixels = vec![3_u16, 255, 4095];
    let entries = BTreeMap::from([(1_u8, "x".to_owned())]);

    assert_eq!(encode(&pixels), create_text(&[3, 3, 255, 4095]));
    assert_eq!(decode::<Vec<u16>>(&encode(&pixels)), Ok(pixels));
    assert_eq!(
        decode::<BTreeMap<u8, String>>(&encode(&entries)),
        Ok(entries)
    );
    assert_eq!(encode(&Some(true)), create_text(&[1, 1]));
    assert_eq!(encode(&None::<bool>), create_text(&[0]));
}

#[test]
fn should_write_15_flag_bits_in_each_unit() {
    let mut writer = TermbaseWriter::new();

    writer.write_flags(&[0x7fff, 0b11]);

    let text = writer.into_text();
    let mut reader = TermbaseReader::new(&text);

    assert_eq!(text, create_text(&[0x7fff, 0b11]));
    assert_eq!(reader.read_flags(0x7fff), Ok(0x7fff));
    assert_eq!(
        reader.read_flags(0b1),
        Err(Error::Decode(DecodeFailure::InvalidFlags))
    );
}

#[test]
fn should_reject_characters_outside_the_units() {
    assert_eq!(
        decode::<u32>("7"),
        Err(Error::Decode(DecodeFailure::InvalidCharacter))
    );
    assert_eq!(
        decode::<u32>(
            &char::from_u32(Unit::FIRST + Unit::COUNT)
                .unwrap()
                .to_string()
        ),
        Err(Error::Decode(DecodeFailure::InvalidCharacter))
    );
}

#[test]
fn should_reject_trailing_input_a_short_string_and_a_varuint_beyond_64_bits() {
    assert_eq!(
        decode::<u8>(&create_text(&[1, 2])),
        Err(Error::Decode(DecodeFailure::InputRemainder))
    );
    assert_eq!(
        decode::<String>(&format!("{}ab", create_text(&[3]))),
        Err(Error::Decode(DecodeFailure::InputEnd))
    );
    assert_eq!(
        decode::<u64>(&create_text(&[0x7fff, 0x7fff, 0x7fff, 0x7fff, 0x7fff, 1])),
        Err(Error::Decode(DecodeFailure::IntegerOverflow))
    );
}

#[test]
fn should_reject_a_string_length_that_splits_a_surrogate_pair() {
    assert_eq!(
        decode::<String>(&format!("{}\u{1f600}", create_text(&[1]))),
        Err(Error::Decode(DecodeFailure::InvalidCharacter))
    );
}
