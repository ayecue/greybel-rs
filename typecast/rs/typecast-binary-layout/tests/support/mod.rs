use typecast_binary_layout::{BinaryLayout, Bit, FieldsPlan, TypeContent};
use typedef_schema::{AdditionTable, Schema};

static ADDITIONS: AdditionTable = AdditionTable::EMPTY;

pub const fn bit(byte: usize, mask: u8) -> Bit {
    Bit { byte, mask }
}

pub fn schema(source: &str) -> Schema {
    Schema::parse(source).expect("the test schema is accepted")
}

pub fn layout(schema: &Schema) -> BinaryLayout<'_> {
    BinaryLayout::of(schema, &ADDITIONS)
}

pub fn struct_fields_plan<'s>(layout: &'s BinaryLayout<'s>, index: usize) -> &'s FieldsPlan<'s> {
    match &layout.types()[index].content {
        TypeContent::Struct(fields) => fields,
        content => panic!("a struct, not {content:?}"),
    }
}
