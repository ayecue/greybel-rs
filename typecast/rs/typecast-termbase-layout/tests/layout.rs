use typecast_termbase_layout::TypeContent;

use crate::support::{UNIT_LIST, create_layout, find_error, parse_schema};

#[test]
fn should_list_fields_in_recorded_order_and_mark_unit_lists() {
    let schema = parse_schema(&format!(
        "{UNIT_LIST}enum Side {{ Top, Bottom }}\nstruct Point {{ x: i32, y: i32 }}\nstruct S {{ a: u8, b: i64, c: bool, d: Side, e: list<list<Point>>, f: string, @unit_list g: list<u16> }}"
    ));
    let layout = create_layout(&schema).expect("a termbase schema");
    let fields: Vec<(&str, bool)> = layout
        .find_struct_fields("S")
        .fields()
        .map(|field| (field.field.name.as_str(), field.is_unit_list))
        .collect();

    assert_eq!(
        fields,
        [
            ("a", false),
            ("b", false),
            ("c", false),
            ("d", false),
            ("e", false),
            ("f", false),
            ("g", true)
        ]
    );
}

#[test]
fn should_give_unit_variants_no_fields() {
    let schema = parse_schema("union U { A, B { x: u32 } }");
    let layout = create_layout(&schema).expect("a termbase schema");
    let TypeContent::Union(variants) = &layout.types()[0].content else {
        panic!("a union");
    };

    assert!(variants[0].fields.is_empty());
    assert_eq!(variants[1].index, 1);
    assert!(!variants[1].fields.is_empty());
}

#[test]
fn should_reject_items_without_a_termbase_form() {
    assert_eq!(
        find_error("struct S { a?: u32 }"),
        "termbase doesn't support the optional field `S.a`"
    );
    assert_eq!(
        find_error("union U { A { a: u32? } }"),
        "termbase doesn't support the nullable type of `U.A.a`"
    );
    assert_eq!(
        find_error("struct S { a: list<f32> }"),
        "termbase doesn't support the number type of `S.a`; use integers or f64"
    );
    assert_eq!(
        find_error("struct S { a: u32(1..) }"),
        "termbase doesn't support the requirements of `S.a`"
    );
    assert_eq!(
        find_error("union U { A(u32) }"),
        "termbase doesn't support the value of variant `U.A`; give it fields"
    );
    assert_eq!(
        find_error("struct S { a: record<string, u32> }"),
        "termbase doesn't support the record of `S.a`"
    );
}

#[test]
fn should_accept_unit_lists_of_unsigned_integers_only() {
    for ty in ["u8", "u16", "u32"] {
        let schema = parse_schema(&format!(
            "{UNIT_LIST}struct S {{ @unit_list a: list<{ty}> }}"
        ));

        assert!(create_layout(&schema).is_ok(), "{ty}");
    }

    for ty in ["list<i32>", "list<u64>", "string", "u16"] {
        assert_eq!(
            find_error(&format!("{UNIT_LIST}struct S {{ @unit_list a: {ty} }}")),
            "termbase doesn't support `@unit_list` on `S.a`, which isn't a list of u8, u16 or u32",
            "{ty}"
        );
    }
}
