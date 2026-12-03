use typecast_termbase_layout::{LayoutError, TermbaseLayout};
use typedef_schema::{AdditionTable, Schema};

static ADDITIONS: AdditionTable = AdditionTable::EMPTY;

pub const UNIT_LIST: &str = "const tag unit_list on field;\n";

pub fn parse_schema(source: &str) -> Schema {
    Schema::parse(source).expect("the test schema is accepted")
}

pub fn create_layout(schema: &Schema) -> Result<TermbaseLayout<'_>, LayoutError> {
    TermbaseLayout::new(schema, &ADDITIONS)
}

pub fn find_error(source: &str) -> String {
    create_layout(&parse_schema(source))
        .expect_err("the schema has an item termbase rejects")
        .to_string()
}
