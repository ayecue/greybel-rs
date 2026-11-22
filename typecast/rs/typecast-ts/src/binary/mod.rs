pub(crate) mod member_builder;
pub(crate) mod statements;

use oxc_ast::ast::{BinaryOperator, ClassElement, Statement};
use oxc_span::SPAN;
use typecast_binary_layout::{FieldsPlan, PayloadPlan, TypeContent, TypePlan, VariantPlan};
use typedef_schema::{TypeDeclaration, TypeShape, Variant};
use typedef_ts::{BODY_KEY, ModifierContainer, Parameter, Ts, TsCodec, VALUE_PROPERTY};

use crate::BODY;
use crate::binary::member_builder::BinaryMemberBuilder;
use crate::binary::statements::BinaryStatementBuilder;

const INDEX: &str = "index";
const RANGE_ERROR: &str = "RangeError";

/// The binary codec of declared types: `write` and `read` members of their classes, and `write` and `read`
/// functions of enumerations.
pub struct BinaryCodec<'t, 'a> {
    ts: &'t Ts<'a>,
    codec: &'t BinaryStatementBuilder<'t, 'a>,
}

impl<'t, 'a> BinaryCodec<'t, 'a> {
    pub fn new(codec: &'t BinaryStatementBuilder<'t, 'a>) -> Self {
        Self {
            ts: codec.ts(),
            codec,
        }
    }

    fn find_plan(&self, declaration: &TypeDeclaration) -> &'t TypePlan<'t> {
        self.codec
            .layout()
            .find_type(&declaration.name)
            .expect("the plan has every declared type")
    }

    fn find_variant_plan(&self, union: &TypeDeclaration, variant: &Variant) -> &'t VariantPlan<'t> {
        let TypeContent::Union(variants) = &self.find_plan(union).content else {
            unreachable!("`union` is a union");
        };

        variants
            .iter()
            .find(|plan| plan.variant.name == variant.name)
            .expect("the plan has every variant")
    }

    fn generate_value_variant_members(
        &self,
        class: &str,
        header_statements: Vec<Statement<'a>>,
        shape: &TypeShape<'_>,
    ) -> Vec<ClassElement<'a>> {
        let ts = self.ts;

        self.codec.reset_locals();

        let mut write = header_statements;

        write.push(ts.create_const(
            BODY,
            None,
            ts.create_index(ts.create_this(), ts.create_id(BODY_KEY)),
        ));
        write.extend(
            self.codec
                .write_value(shape, &format!("{BODY}.{VALUE_PROPERTY}")),
        );
        self.codec.reset_locals();

        let mut read = self.codec.read_value(shape, VALUE_PROPERTY);

        read.push(ts.create_return(Some(ts.create_new(
            ts.create_path(class),
            vec![ts.create_object(vec![(VALUE_PROPERTY, ts.create_id(VALUE_PROPERTY))])],
        ))));

        vec![
            ts.create_method(
                SPAN,
                "write",
                vec![BinaryMemberBuilder::create_writer_parameter(ts)],
                ts.create_void_type(),
                write,
                ModifierContainer::OVERRIDE,
            ),
            ts.create_method(
                SPAN,
                "read",
                vec![BinaryMemberBuilder::create_reader_parameter(ts)],
                ts.create_type(class, Vec::new()),
                read,
                ModifierContainer::STATIC,
            ),
        ]
    }
}

impl<'a> TsCodec<'a> for BinaryCodec<'_, 'a> {
    fn generate_struct_members(&self, declaration: &TypeDeclaration) -> Vec<ClassElement<'a>> {
        let TypeContent::Struct(fields) = &self.find_plan(declaration).content else {
            unreachable!("`declaration` is a struct");
        };
        let members = BinaryMemberBuilder::new(self.codec, fields, declaration.name.clone());

        vec![
            members.generate_write(false, Vec::new()),
            members.generate_read(),
        ]
    }

    fn generate_union_members(&self, declaration: &TypeDeclaration) -> Vec<ClassElement<'a>> {
        let ts = self.ts;
        let name = &declaration.name;
        let TypeContent::Union(variants) = &self.find_plan(declaration).content else {
            unreachable!("`declaration` is a union");
        };
        let cases = variants
            .iter()
            .map(|plan| {
                let variant = format!("{name}.{}", plan.variant.name);
                let read = ts.create_method_call(
                    ts.create_path(&variant),
                    "read",
                    vec![ts.create_id("reader")],
                );

                (
                    ts.create_number_literal(plan.index),
                    vec![ts.create_return(Some(read))],
                )
            })
            .collect();
        let unknown = ts.create_throw(ts.create_new(
            ts.create_id(RANGE_ERROR),
            vec![ts.create_template(
                &["no variant ", &format!(" of `{name}`")],
                vec![ts.create_id(INDEX)],
            )],
        ));

        vec![
            ts.create_abstract_method(
                "write",
                vec![BinaryMemberBuilder::create_writer_parameter(ts)],
                ts.create_void_type(),
            ),
            ts.create_method(
                SPAN,
                "read",
                vec![BinaryMemberBuilder::create_reader_parameter(ts)],
                ts.create_type(name, Vec::new()),
                vec![
                    ts.create_const(
                        INDEX,
                        None,
                        ts.create_method_call(ts.create_id("reader"), "readU32", Vec::new()),
                    ),
                    ts.create_switch(ts.create_id(INDEX), cases, vec![unknown]),
                ],
                ModifierContainer::STATIC,
            ),
        ]
    }

    fn generate_variant_members(
        &self,
        union: &TypeDeclaration,
        variant: &Variant,
    ) -> Vec<ClassElement<'a>> {
        let ts = self.ts;
        let plan = self.find_variant_plan(union, variant);
        let class = format!("{}.{}", union.name, variant.name);
        let header_statements: Vec<Statement<'a>> = self
            .codec
            .create_version_guard(plan.since)
            .into_iter()
            .chain([ts.create_expression_statement(ts.create_method_call(
                ts.create_id("writer"),
                "writeU32",
                vec![ts.create_number_literal(plan.index)],
            ))])
            .collect();
        let empty = FieldsPlan { blocks: Vec::new() };
        let fields = match &plan.payload {
            PayloadPlan::Value(shape) => {
                return self.generate_value_variant_members(&class, header_statements, shape);
            }
            PayloadPlan::Unit => &empty,
            PayloadPlan::Fields(fields) => fields,
        };
        let members = BinaryMemberBuilder::new(self.codec, fields, class);

        vec![
            members.generate_write(true, header_statements),
            members.generate_read(),
        ]
    }

    fn generate_enumeration_functions(&self, declaration: &TypeDeclaration) -> Vec<Statement<'a>> {
        let ts = self.ts;
        let name = &declaration.name;
        let TypeContent::Enumeration(members) = &self.find_plan(declaration).content else {
            unreachable!("`declaration` is an enumeration");
        };
        let write = ts.create_exported_function(
            "write",
            vec![
                BinaryMemberBuilder::create_writer_parameter(ts),
                Parameter::new(VALUE_PROPERTY, ts.create_type(name, Vec::new())),
            ],
            ts.create_void_type(),
            members
                .iter()
                .filter_map(|plan| {
                    let guard = self.codec.create_version_guard(plan.since)?;

                    Some(ts.create_if(
                        ts.create_binary(
                            ts.create_id(VALUE_PROPERTY),
                            BinaryOperator::StrictEquality,
                            ts.create_path(&format!("{name}.{}", plan.member.name)),
                        ),
                        vec![guard],
                        None,
                    ))
                })
                .chain([ts.create_expression_statement(ts.create_method_call(
                    ts.create_id("writer"),
                    "writeU32",
                    vec![ts.create_id(VALUE_PROPERTY)],
                ))])
                .collect(),
        );
        let count =
            u32::try_from(members.len()).expect("an enumeration has fewer than 2^32 members");
        let positional = (0..).zip(members).all(|(index, plan)| plan.value == index);
        let is_unknown = if positional {
            ts.create_binary(
                ts.create_id(VALUE_PROPERTY),
                BinaryOperator::GreaterEqualThan,
                ts.create_number_literal(count),
            )
        } else {
            ts.create_binary(
                ts.create_index(ts.create_id(name), ts.create_id(VALUE_PROPERTY)),
                BinaryOperator::StrictEquality,
                ts.create_undefined_literal(),
            )
        };
        let unknown = ts.create_throw(ts.create_new(
            ts.create_id(RANGE_ERROR),
            vec![ts.create_template(
                &["no member ", &format!(" of `{name}`")],
                vec![ts.create_id(VALUE_PROPERTY)],
            )],
        ));
        let read = ts.create_exported_function(
            "read",
            vec![BinaryMemberBuilder::create_reader_parameter(ts)],
            ts.create_type(name, Vec::new()),
            vec![
                ts.create_const(
                    VALUE_PROPERTY,
                    None,
                    ts.create_method_call(ts.create_id("reader"), "readU32", Vec::new()),
                ),
                ts.create_if(is_unknown, vec![unknown], None),
                ts.create_return(Some(ts.create_id(VALUE_PROPERTY))),
            ],
        );

        vec![write, read]
    }
}
