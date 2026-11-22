use oxc_ast::ast::{Expression, Statement};
use typecast_binary_layout::{Bit, BlockPlan, FieldPlan, FieldValue, FieldsPlan};
use typedef_schema::{Length, Name, TypeShape};
use typedef_ts::TsName;

use super::{BinaryStatementBuilder, Side};

const FLAGS: &str = "flags";
const VALUE: &str = "value";
const ITEM: &str = "item";
const KEY: &str = "key";
const COUNT: &str = "count";
const PUSH: &str = "push";
const BINARY_READER: &str = "BinaryReader";
const SET_OBJECT_PROPERTY: &str = "setObjectProperty";
const MAP: &str = "Map";
const MAP_SET: &str = "set";
const READ: &str = "read";

pub struct ReadField {
    pub property: String,
    pub local: String,
}

impl<'a> BinaryStatementBuilder<'_, 'a> {
    pub fn read_fields(&self, plan: &FieldsPlan<'_>) -> (Vec<Statement<'a>>, Vec<ReadField>) {
        let ts = self.ts;
        let mut statements = Vec::new();
        let mut fields = Vec::new();

        for block in &plan.blocks {
            if block.since == 0 {
                let (read, block_fields) = self.read_block(block);

                statements.extend(read);
                fields.extend(block_fields);
                continue;
            }

            let (read, block_fields) = self.read_block_into(block);

            for plan in &block.fields {
                let local = plan.field.name.to_local_name();
                let type_and_value = match &plan.default {
                    Some(default) => (
                        self.types.map_type(&plan.ty),
                        self.types.map_value(default, &plan.ty),
                    ),
                    None => (
                        ts.create_union_type(vec![
                            self.types.map_type(&plan.ty),
                            ts.create_undefined_type(),
                        ]),
                        ts.create_undefined_literal(),
                    ),
                };

                statements.push(ts.create_let(&local, type_and_value.0, type_and_value.1));
            }

            statements.push(ts.create_if(self.create_reader_minor_check(block.since), read, None));
            fields.extend(block_fields);
        }

        (statements, fields)
    }

    fn read_block(&self, block: &BlockPlan<'_>) -> (Vec<Statement<'a>>, Vec<ReadField>) {
        let mut statements = Vec::new();
        let flags = self.read_flags(block, &mut statements);
        let mut fields = Vec::new();

        for field in &block.fields {
            if let FieldValue::Flatten { fields: inner, .. } = &field.value {
                let (read, inner) = self.read_fields(inner);

                statements.extend(self.wrap_in_field(
                    Side::Reader,
                    field.position,
                    &field.ty,
                    read,
                ));
                fields.extend(inner);
                continue;
            }

            let local = field.field.name.to_local_name();
            let read = self.read_field(field, &flags, &local);

            statements.extend(self.wrap_in_field(Side::Reader, field.position, &field.ty, read));
            fields.push(ReadField {
                property: field.field.name.to_property_name(),
                local,
            });
        }

        (statements, fields)
    }

    fn read_block_into(&self, block: &BlockPlan<'_>) -> (Vec<Statement<'a>>, Vec<ReadField>) {
        let ts = self.ts;
        let mut statements = Vec::new();
        let flags = self.read_flags(block, &mut statements);
        let mut fields = Vec::new();

        for field in &block.fields {
            let local = field.field.name.to_local_name();
            let read = self.create_local(VALUE);
            let value = self.read_field(field, &flags, &read);

            statements.extend(self.wrap_in_field(Side::Reader, field.position, &field.ty, value));
            statements.push(ts.create_expression_statement(
                ts.create_assignment(ts.create_id(&local), ts.create_id(&read)),
            ));
            fields.push(ReadField {
                property: field.field.name.to_property_name(),
                local,
            });
        }

        (statements, fields)
    }

    fn read_flags(
        &self,
        block: &BlockPlan<'_>,
        statements: &mut Vec<Statement<'a>>,
    ) -> Vec<String> {
        let ts = self.ts;

        block
            .flags
            .iter()
            .map(|mask| {
                let local = self.create_local(FLAGS);

                statements.push(ts.create_const(
                    &local,
                    None,
                    self.create_reader_call("readFlags", vec![ts.create_number_literal(*mask)]),
                ));

                local
            })
            .collect()
    }

    fn read_field(
        &self,
        field: &FieldPlan<'_>,
        flags: &[String],
        local: &str,
    ) -> Vec<Statement<'a>> {
        let ts = self.ts;
        let (value, ty) = match &field.value {
            FieldValue::Flag(bit) => (Some(self.is_set(flags, *bit)), None),
            FieldValue::Value(ty) => (self.read_expression(ty), Some(ty)),
            FieldValue::Flatten { .. } => unreachable!("flattened fields are read in their place"),
        };
        let Some(value) = value else {
            return ty.map_or_else(Vec::new, |ty| {
                self.read_field_statements(field, ty, flags, local)
            });
        };
        let value = match field.presence.non_null {
            Some(bit) => {
                ts.create_conditional(self.is_set(flags, bit), value, ts.create_null_literal())
            }
            None => value,
        };
        let value = match field.presence.present {
            Some(bit) => ts.create_conditional(
                self.is_set(flags, bit),
                value,
                ts.create_undefined_literal(),
            ),
            None => value,
        };

        vec![ts.create_const(local, None, value)]
    }

    fn read_field_statements(
        &self,
        field: &FieldPlan<'_>,
        ty: &TypeShape<'_>,
        flags: &[String],
        local: &str,
    ) -> Vec<Statement<'a>> {
        let ts = self.ts;

        if field.presence.is_required() {
            return self.read_value(ty, local);
        }

        let mut type_list = vec![self.types.map_type(ty)];
        let mut initial = ts.create_undefined_literal();

        if field.presence.non_null.is_some() {
            type_list.push(ts.create_null_type());
            initial = ts.create_null_literal();
        }

        if field.presence.present.is_some() {
            type_list.push(ts.create_undefined_type());
            initial = ts.create_undefined_literal();
        }

        let read = |presence: Option<Bit>| {
            let value = self.create_local(VALUE);
            let mut statements = self.read_value(ty, &value);

            statements.push(ts.create_expression_statement(
                ts.create_assignment(ts.create_id(local), ts.create_id(&value)),
            ));

            match presence {
                Some(bit) => {
                    let alternate = field.presence.present.is_some().then(|| {
                        vec![ts.create_expression_statement(
                            ts.create_assignment(ts.create_id(local), ts.create_null_literal()),
                        )]
                    });

                    vec![ts.create_if(self.is_set(flags, bit), statements, alternate)]
                }
                None => statements,
            }
        };
        let present = read(field.presence.non_null);
        let mut statements = vec![ts.create_let(local, ts.create_union_type(type_list), initial)];

        match field.presence.present {
            Some(bit) => statements.push(ts.create_if(self.is_set(flags, bit), present, None)),
            None => statements.extend(present),
        }

        statements
    }

    pub fn read_expression(&self, ty: &TypeShape<'_>) -> Option<Expression<'a>> {
        let ts = self.ts;

        Some(match ty {
            TypeShape::Bool => self.create_reader_call("readBool", Vec::new()),
            TypeShape::Char => self.create_reader_call("readChar", Vec::new()),
            TypeShape::String(requirements) if !requirements.is_any() => self.create_reader_call(
                "readValidatedString",
                self.requirements.create_string_arguments(requirements),
            ),
            TypeShape::String(_) => self.create_reader_call("readString", Vec::new()),
            TypeShape::Bytes(length) if !length.is_any() => self.create_reader_call(
                "readValidatedBytes",
                self.requirements.create_length_arguments(*length),
            ),
            TypeShape::Bytes(_) => self.create_reader_call("readBytes", Vec::new()),
            TypeShape::Number(kind, _) => {
                let value = self.create_reader_call(
                    &format!("read{}", Name::of_snake(kind.keyword()).to_pascal()),
                    Vec::new(),
                );

                match self.requirements.create_bound_arguments(ty) {
                    Some(mut bounds) => {
                        bounds.insert(0, value);

                        self.create_reader_call("validateRange", bounds)
                    }
                    None => value,
                }
            }
            TypeShape::Struct(name) | TypeShape::Union(name) | TypeShape::Enumeration(name) => {
                ts.create_method_call(ts.create_id(name), READ, vec![ts.create_id(super::READER)])
            }
            TypeShape::Nullable(inner) => ts.create_conditional(
                self.create_reader_call("readBool", Vec::new()),
                self.read_expression(inner)?,
                ts.create_null_literal(),
            ),
            TypeShape::List(..) | TypeShape::Record { .. } => return None,
        })
    }

    fn read_length(&self, length: Length) -> Expression<'a> {
        if length.is_any() {
            return self.create_reader_call("readLength", Vec::new());
        }

        self.create_reader_call(
            "readValidatedLength",
            self.requirements.create_length_arguments(length),
        )
    }

    pub fn read_value(&self, ty: &TypeShape<'_>, target: &str) -> Vec<Statement<'a>> {
        let ts = self.ts;

        if let Some(value) = self.read_expression(ty) {
            return vec![ts.create_const(target, None, value)];
        }

        match ty {
            TypeShape::List(item, length) => {
                let count = self.create_local(COUNT);
                let body = match self.read_expression(item) {
                    Some(value) => {
                        vec![ts.create_expression_statement(ts.create_method_call(
                            ts.create_id(target),
                            PUSH,
                            vec![value],
                        ))]
                    }
                    None => {
                        let local = self.create_local(ITEM);
                        let mut body = self.read_value(item, &local);

                        body.push(ts.create_expression_statement(ts.create_method_call(
                            ts.create_id(target),
                            PUSH,
                            vec![ts.create_id(&local)],
                        )));

                        body
                    }
                };
                let mut statements = vec![ts.create_const(
                    target,
                    Some(self.types.map_type(ty)),
                    ts.create_array_literal(Vec::new()),
                )];
                let start = self.read_length(*length);

                statements.extend(self.create_item_loop(
                    Side::Reader,
                    self.requires(item),
                    body,
                    |body| ts.create_repeat(&count, start, body),
                ));

                statements
            }
            TypeShape::Record {
                key: key_shape,
                value: item,
                length,
            } => {
                let count = self.create_local(COUNT);
                let key = self.create_local(KEY);
                let local = self.create_local(ITEM);
                let validates = self.requires(key_shape) || self.requires(item);
                let is_object = matches!(**key_shape, TypeShape::String(_));
                let mut body = self.read_value(key_shape, &key);

                body.extend(self.read_value(item, &local));
                body.push(ts.create_expression_statement(if is_object {
                    ts.create_method_call(
                        ts.create_id(BINARY_READER),
                        SET_OBJECT_PROPERTY,
                        vec![
                            ts.create_id(target),
                            ts.create_id(&key),
                            ts.create_id(&local),
                        ],
                    )
                } else {
                    ts.create_method_call(
                        ts.create_id(target),
                        MAP_SET,
                        vec![ts.create_id(&key), ts.create_id(&local)],
                    )
                }));

                let mut statements = vec![if is_object {
                    ts.create_const(
                        target,
                        Some(self.types.map_type(ty)),
                        ts.create_object(Vec::new()),
                    )
                } else {
                    let map = ts.create_type(
                        MAP,
                        vec![self.types.map_type(key_shape), self.types.map_type(item)],
                    );

                    ts.create_const(
                        target,
                        Some(map),
                        ts.create_new(ts.create_id(MAP), Vec::new()),
                    )
                }];
                let start = self.read_length(*length);

                statements.extend(
                    self.create_item_loop(Side::Reader, validates, body, |body| {
                        ts.create_repeat(&count, start, body)
                    }),
                );

                statements
            }
            TypeShape::Nullable(inner) => {
                let local = self.create_local(VALUE);
                let mut present = self.read_value(inner, &local);

                present.push(ts.create_expression_statement(
                    ts.create_assignment(ts.create_id(target), ts.create_id(&local)),
                ));

                vec![
                    ts.create_let(target, self.types.map_type(ty), ts.create_null_literal()),
                    ts.create_if(
                        self.create_reader_call("readBool", Vec::new()),
                        present,
                        None,
                    ),
                ]
            }
            _ => unreachable!("the other values are read by an expression"),
        }
    }
}
