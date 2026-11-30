use greybel_core::PositionEncoding;

use super::super::{Text, TextUnitView};
use super::UnitIndexCache;

const ENCODINGS: [PositionEncoding; 3] = [
    PositionEncoding::Utf8,
    PositionEncoding::Utf16,
    PositionEncoding::Utf32,
];

const SAMPLE: &str = "aé😀b";

#[test]
fn should_index_like_a_scan_at_every_position() {
    let text = Text::new(SAMPLE.repeat(40) + "end");
    let cache = UnitIndexCache::default();

    for encoding in ENCODINGS {
        let scanned = TextUnitView::new(&text, encoding);
        let index = cache
            .find_index(&text, encoding)
            .expect("a long non-ASCII text");
        let indexed = TextUnitView::with_index(&text, encoding, index);

        assert_eq!(indexed.len(), scanned.len());

        for start in 0..=scanned.len() {
            assert_eq!(
                indexed.find("b", start),
                scanned.find("b", start),
                "{start}"
            );

            for end in start..=scanned.len().min(start + 70) {
                assert_eq!(
                    indexed.slice(start..end).to_string(),
                    scanned.slice(start..end).to_string(),
                    "{encoding:?} {start}..{end}"
                );
            }
        }

        for (byte, _) in text.char_indices() {
            assert_eq!(indexed.units_before(byte), scanned.units_before(byte));
        }

        cache.entries.borrow_mut().clear();
    }
}

#[test]
fn should_reuse_the_index_of_a_cached_text() {
    let text = Text::new(SAMPLE.repeat(40) + "end");
    let cache = UnitIndexCache::default();

    let first = cache
        .find_index(&text, PositionEncoding::Utf16)
        .expect("an index");
    let second = cache
        .find_index(&text, PositionEncoding::Utf16)
        .expect("an index");

    assert!(std::rc::Rc::ptr_eq(&first, &second));
}

#[test]
fn should_not_index_ascii_or_short_texts() {
    let cache = UnitIndexCache::default();

    let ascii = cache.find_index(&Text::new("a".repeat(1000)), PositionEncoding::Utf16);
    let short = cache.find_index(&Text::new("é"), PositionEncoding::Utf16);

    assert!(ascii.is_none() && short.is_none());
}
