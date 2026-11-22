use typecast_binary_layout::{BinaryLayout, FieldValue, PayloadPlan, TypeContent};
use typedef_schema::{
    Length, Schema, StringRequirementContainer, TypeShape, Version, VersionHistory,
};

use crate::support::{bit, layout, schema, struct_fields_plan};

#[test]
fn should_continue_the_flags_in_another_byte() {
    let schema = schema(
        "struct S { a: bool, b: bool, c: bool, d: bool, e: bool, f: bool, g: bool, h: bool?, i: u8 }",
    );
    let layout = layout(&schema);

    let fields = struct_fields_plan(&layout, 0);

    assert_eq!(
        fields.blocks[0].fields[7].presence.non_null,
        Some(bit(0, 0x80))
    );
    assert_eq!(
        fields.blocks[0].fields[7].value,
        FieldValue::Flag(bit(1, 1))
    );
    assert_eq!(fields.blocks[0].flags, [0xff, 1]);
}

#[test]
fn should_lay_out_no_flags_without_booleans_or_presences() {
    let schema = schema("struct S { a: string, b: list<bool> }");
    let layout = layout(&schema);

    assert_eq!(
        struct_fields_plan(&layout, 0).blocks[0].flags,
        Vec::<u8>::new()
    );
}

#[test]
fn should_resolve_what_declared_types_are() {
    let schema =
        schema("struct S { u: U, e: list<E?>, s: record<S> }\nunion U { A, B(E) }\nenum E { X }");
    let layout = layout(&schema);

    let tys: Vec<_> = struct_fields_plan(&layout, 0)
        .fields()
        .map(|field| field.ty.clone())
        .collect();

    assert_eq!(
        tys,
        [
            TypeShape::Union("U"),
            TypeShape::List(
                Box::new(TypeShape::Nullable(Box::new(TypeShape::Enumeration("E")))),
                Length::ANY
            ),
            TypeShape::Record {
                key: Box::new(TypeShape::String(&StringRequirementContainer::default())),
                value: Box::new(TypeShape::Struct("S")),
                length: Length::ANY,
            },
        ]
    );

    let TypeContent::Union(variants) = &layout.types()[1].content else {
        panic!("a union");
    };

    assert_eq!(
        variants
            .iter()
            .map(|variant| (variant.index, variant.payload.clone()))
            .collect::<Vec<_>>(),
        [
            (0, PayloadPlan::Unit),
            (1, PayloadPlan::Value(TypeShape::Enumeration("E")))
        ]
    );
}

#[test]
fn should_plan_a_flattened_struct_in_its_place() {
    let schema = schema(
        "struct Outer { first: bool, flatten inner: Inner, last: bool }\nstruct Inner { flag: bool, text: string }",
    );
    let layout = layout(&schema);

    let outer = struct_fields_plan(&layout, 0);
    let FieldValue::Flatten { name, fields } = &outer.blocks[0].fields[1].value else {
        panic!("a flattened struct");
    };

    assert_eq!(*name, "Inner");
    assert_eq!(fields.blocks[0].flags, [1]);
    assert_eq!(outer.blocks[0].flags, [0b11]);

    let properties: Vec<&str> = outer
        .properties()
        .iter()
        .map(|field| field.field.name.as_str())
        .collect();

    assert_eq!(properties, ["first", "flag", "text", "last"]);
}

#[test]
fn should_write_members_as_their_values_else_their_positions() {
    let schema = schema("enum E { A, B }\nenum F { A = 7, B = 3 }");
    let layout = layout(&schema);

    let values: Vec<Vec<u32>> = layout
        .types()
        .iter()
        .map(|plan| match &plan.content {
            TypeContent::Enumeration(members) => {
                members.iter().map(|member| member.value).collect()
            }
            _ => panic!("an enumeration"),
        })
        .collect();

    assert_eq!(values, [vec![0, 1], vec![7, 3]]);
}

#[test]
fn should_put_the_fields_of_each_minor_in_their_own_block() {
    let versions = VersionHistory::<Schema>::of_sources(
        "test",
        &[
            (Version::new(1, 0), "struct S { a: bool, b: u8 }"),
            (Version::new(1, 1), "struct S { a: bool, b: u8, c?: bool }"),
        ],
    )
    .expect("the test versions are accepted");
    let latest = versions.latest().expect("a latest version");

    let layout = BinaryLayout::of(&latest.definition, &latest.additions);

    let blocks: Vec<(u16, usize, Vec<u8>)> = struct_fields_plan(&layout, 0)
        .blocks
        .iter()
        .map(|block| (block.since, block.fields.len(), block.flags.clone()))
        .collect();

    assert_eq!(blocks, [(0, 2, vec![1]), (1, 1, vec![0b11])]);
}
