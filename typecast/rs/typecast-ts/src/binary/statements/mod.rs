mod read;
mod validations;
mod write;

use std::cell::Cell;

use oxc_ast::ast::{BinaryOperator, Expression, Statement};
pub use read::ReadField;
use typecast_binary_layout::{BinaryLayout, Bit, FieldPlan, FieldValue};
use typedef_ts::{Ts, TsTypeMapper};
pub use validations::Side;

use crate::requirements::TsRequirementBuilder;

const WRITER: &str = "writer";
const READER: &str = "reader";
const MINOR: &str = "minor";
pub const ENCODE_ERROR: &str = "EncodeError";
pub const ENCODE_FAILURE: &str = "EncodeFailure";
const UNAVAILABLE_FAILURE: &str = "EncodeFailure.Unavailable";
const PRESENT: u8 = 1;
const ABSENT: u8 = 0;

/// Builds the statements that write and read values with typecast-binary's `BinaryWriter` and `BinaryReader`.
pub struct BinaryStatementBuilder<'t, 'a> {
    ts: &'t Ts<'a>,
    layout: &'t BinaryLayout<'t>,
    types: TsTypeMapper<'t, 'a>,
    requirements: TsRequirementBuilder<'t, 'a>,
    locals: Cell<usize>,
}

impl<'t, 'a> BinaryStatementBuilder<'t, 'a> {
    pub fn new(ts: &'t Ts<'a>, layout: &'t BinaryLayout<'t>) -> Self {
        Self {
            ts,
            layout,
            types: TsTypeMapper::new(ts),
            requirements: TsRequirementBuilder::new(ts, layout.requirements()),
            locals: Cell::new(0),
        }
    }

    pub fn layout(&self) -> &'t BinaryLayout<'t> {
        self.layout
    }

    pub fn ts(&self) -> &'t Ts<'a> {
        self.ts
    }

    pub fn types(&self) -> &TsTypeMapper<'t, 'a> {
        &self.types
    }

    pub fn requirements(&self) -> &TsRequirementBuilder<'t, 'a> {
        &self.requirements
    }

    pub fn reset_locals(&self) {
        self.locals.set(0);
    }

    fn create_local(&self, base: &str) -> String {
        let index = self.locals.get();

        self.locals.set(index + 1);

        format!("{base}{index}")
    }

    fn create_writer_call(&self, method: &str, arguments: Vec<Expression<'a>>) -> Expression<'a> {
        self.ts
            .create_method_call(self.ts.create_id(WRITER), method, arguments)
    }

    fn create_reader_call(&self, method: &str, arguments: Vec<Expression<'a>>) -> Expression<'a> {
        self.ts
            .create_method_call(self.ts.create_id(READER), method, arguments)
    }

    fn is_set(&self, flags: &[String], bit: Bit) -> Expression<'a> {
        let ts = self.ts;
        let bit_value = ts.create_binary(
            ts.create_id(&flags[bit.byte]),
            BinaryOperator::BitwiseAnd,
            ts.create_number_literal(bit.mask),
        );

        ts.create_binary(
            ts.wrap_in_parens(bit_value),
            BinaryOperator::StrictInequality,
            ts.create_number_literal(0),
        )
    }

    fn create_writer_minor_check(&self, since: u16) -> Expression<'a> {
        let ts = self.ts;

        ts.create_binary(
            ts.create_member(ts.create_id(WRITER), MINOR),
            BinaryOperator::GreaterEqualThan,
            ts.create_number_literal(since),
        )
    }

    fn create_reader_minor_check(&self, since: u16) -> Expression<'a> {
        let ts = self.ts;

        ts.create_binary(
            ts.create_member(ts.create_id(READER), MINOR),
            BinaryOperator::GreaterEqualThan,
            ts.create_number_literal(since),
        )
    }

    pub fn create_version_guard(&self, since: u16) -> Option<Statement<'a>> {
        let ts = self.ts;

        (since > 0).then(|| {
            ts.create_if(
                ts.create_binary(
                    ts.create_member(ts.create_id(WRITER), MINOR),
                    BinaryOperator::LessThan,
                    ts.create_number_literal(since),
                ),
                vec![ts.create_throw(ts.create_new(
                    ts.create_id(ENCODE_ERROR),
                    vec![ts.create_path(UNAVAILABLE_FAILURE)],
                ))],
                None,
            )
        })
    }

    fn flag(field: &FieldPlan<'_>) -> Option<Bit> {
        match field.value {
            FieldValue::Flag(bit) => Some(bit),
            _ => None,
        }
    }
}
