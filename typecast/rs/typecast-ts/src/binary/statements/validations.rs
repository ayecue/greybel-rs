use oxc_ast::ast::Statement;
use typedef_schema::TypeShape;

use super::BinaryStatementBuilder;

const ENTER: &str = "enter";
const ADVANCE: &str = "advance";
const EXIT: &str = "exit";
const BEFORE_FIRST: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Reader,
    Writer,
}

impl Side {
    fn object(self) -> &'static str {
        match self {
            Self::Reader => super::READER,
            Self::Writer => super::WRITER,
        }
    }
}

impl<'a> BinaryStatementBuilder<'_, 'a> {
    pub fn requires(&self, shape: &TypeShape<'_>) -> bool {
        self.layout.requirements().requires(shape)
    }

    pub fn wrap_in_field(
        &self,
        side: Side,
        position: usize,
        shape: &TypeShape<'_>,
        statements: Vec<Statement<'a>>,
    ) -> Vec<Statement<'a>> {
        if !self.requires(shape) {
            return statements;
        }

        let ts = self.ts;
        let object = side.object();
        let mut within = vec![ts.create_expression_statement(ts.create_method_call(
            ts.create_id(object),
            ENTER,
            vec![ts.create_number_literal(f64::from(
                u32::try_from(position).expect("a position fits 32 bits"),
            ))],
        ))];

        within.extend(statements);
        within.push(ts.create_expression_statement(ts.create_method_call(
            ts.create_id(object),
            EXIT,
            Vec::new(),
        )));

        within
    }

    pub fn create_item_loop(
        &self,
        side: Side,
        validates: bool,
        body: Vec<Statement<'a>>,
        repeat: impl FnOnce(Vec<Statement<'a>>) -> Statement<'a>,
    ) -> Vec<Statement<'a>> {
        if !validates {
            return vec![repeat(body)];
        }

        let ts = self.ts;
        let object = side.object();
        let mut each = vec![ts.create_expression_statement(ts.create_method_call(
            ts.create_id(object),
            ADVANCE,
            Vec::new(),
        ))];

        each.extend(body);

        vec![
            ts.create_expression_statement(ts.create_method_call(
                ts.create_id(object),
                ENTER,
                vec![ts.create_number_literal(BEFORE_FIRST)],
            )),
            repeat(each),
            ts.create_expression_statement(ts.create_method_call(
                ts.create_id(object),
                EXIT,
                Vec::new(),
            )),
        ]
    }
}
