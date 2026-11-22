use std::collections::BTreeMap;

use typedef_core::{AsValueRef, Bytes, FieldTagContainer, Fixed64, Tag, ValueRef};

use crate::support::{HIDDEN, RANGE};

#[test]
fn should_find_a_tag_by_name() {
    let tags = [HIDDEN, RANGE];

    let tag = Tag::find(&tags, "range");

    assert_eq!(tag, Some(&RANGE));
    assert_eq!(Tag::find(&tags, "label"), None);
}

#[test]
fn should_find_the_first_field_with_a_tag() {
    let fields = [
        FieldTagContainer {
            name: "name",
            tags: &[],
        },
        FieldTagContainer {
            name: "secret",
            tags: &[HIDDEN],
        },
    ];

    let field = FieldTagContainer::find_by_tag(&fields, "hidden");

    assert_eq!(field.map(|field| field.name), Some("secret"));
}

#[test]
fn should_convert_values_to_their_dynamic_form() {
    let fixed = Fixed64(7);
    let bytes = Bytes(vec![1, 2]);
    let text = Some("text".to_owned());
    let absent = Option::<u8>::None;
    let list = vec![true];
    let record = BTreeMap::from([("a".to_owned(), 1_u8)]);

    let values = [
        fixed.as_value_ref(),
        bytes.as_value_ref(),
        text.as_value_ref(),
        absent.as_value_ref(),
        list.as_value_ref(),
        record.as_value_ref(),
    ];

    assert_eq!(
        format!("{values:?}"),
        r#"[Integer(7), Bytes([1, 2]), Text("text"), Null, List([Bool(true)]), Record([("a", Integer(1))])]"#
    );
}

#[test]
fn should_read_typed_values_of_a_dynamic_value() {
    let values = [ValueRef::Text("north"), ValueRef::Integer(3)];

    assert_eq!(values.each_ref().map(ValueRef::text), [Some("north"), None]);
    assert_eq!(values.each_ref().map(ValueRef::integer), [None, Some(3)]);
}
