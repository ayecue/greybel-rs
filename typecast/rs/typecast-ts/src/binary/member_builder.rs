use oxc_ast::ast::{ClassElement, Statement};
use oxc_span::SPAN;
use typecast_binary_layout::FieldsPlan;
use typedef_ts::{BODY_KEY, ModifierContainer, Parameter, Ts};

use crate::BODY;
use crate::binary::statements::BinaryStatementBuilder;

pub const WRITER_TYPE: &str = "BinaryWriter";
pub const READER_TYPE: &str = "BinaryReader";

/// The binary `write` and `read` members of a class of fields.
pub struct BinaryMemberBuilder<'p, 't, 'a> {
    ts: &'t Ts<'a>,
    codec: &'t BinaryStatementBuilder<'t, 'a>,
    fields: &'p FieldsPlan<'p>,
    class: String,
}

impl<'p, 't, 'a> BinaryMemberBuilder<'p, 't, 'a> {
    pub fn new(
        codec: &'t BinaryStatementBuilder<'t, 'a>,
        fields: &'p FieldsPlan<'p>,
        class: String,
    ) -> Self {
        Self {
            ts: codec.ts(),
            codec,
            fields,
            class,
        }
    }

    pub fn create_writer_parameter(ts: &Ts<'a>) -> Parameter<'a> {
        Parameter::new("writer", ts.create_type(WRITER_TYPE, Vec::new()))
    }

    pub fn create_reader_parameter(ts: &Ts<'a>) -> Parameter<'a> {
        Parameter::new("reader", ts.create_type(READER_TYPE, Vec::new()))
    }

    /// `write`, an `override` when `is_override` is true, with `header_statements` before the fields.
    pub fn generate_write(
        &self,
        is_override: bool,
        header_statements: Vec<Statement<'a>>,
    ) -> ClassElement<'a> {
        let ts = self.ts;

        self.codec.reset_locals();

        let mut statements = header_statements;

        if !self.fields.properties().is_empty() {
            statements.push(ts.create_const(
                BODY,
                None,
                ts.create_index(ts.create_this(), ts.create_id(BODY_KEY)),
            ));
            statements.extend(self.codec.write_fields(self.fields, BODY));
        }

        ts.create_method(
            SPAN,
            "write",
            vec![Self::create_writer_parameter(ts)],
            ts.create_void_type(),
            statements,
            ModifierContainer::NONE.with_override(is_override),
        )
    }

    pub fn generate_read(&self) -> ClassElement<'a> {
        let ts = self.ts;

        self.codec.reset_locals();

        let (mut statements, fields) = self.codec.read_fields(self.fields);
        let arguments = if fields.is_empty() {
            Vec::new()
        } else {
            vec![
                ts.create_object(
                    fields
                        .iter()
                        .map(|field| (field.property.as_str(), ts.create_id(&field.local)))
                        .collect(),
                ),
            ]
        };

        statements
            .push(ts.create_return(Some(ts.create_new(ts.create_path(&self.class), arguments))));

        ts.create_method(
            SPAN,
            "read",
            vec![Self::create_reader_parameter(ts)],
            ts.create_type(&self.class, Vec::new()),
            statements,
            ModifierContainer::STATIC,
        )
    }
}
