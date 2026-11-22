use duplex_protocol::{MessageMigration, MessagePlan, MessageSegment, MigrationPlan, Symbol};
use oxc_ast::ast::{BinaryOperator, ClassElement, Statement};
use oxc_span::SPAN;
use typedef_schema::Direction;
use typedef_ts::{ModifierContainer, Parameter, Ts, TsMigrationBuilder, TsTypeMapper};

use crate::declaration::{CHANNEL_ERROR, UNAVAILABLE_METHOD};

pub(crate) const OLDER: &str = "older";
pub(crate) const NEWER: &str = "newer";
const MIGRATION: &str = "Migration";
const IMESSAGE: &str = "IMessage";
const MESSAGE_SEGMENT: &str = "MessageSegment";
const SEGMENT: &str = "segment";
const MESSAGE: &str = "message";
const UNUSED_MESSAGE: &str = "_message";
const VALUE: &str = "value";
const TYPE: &str = "type";

pub(crate) struct MigrationClass<'p, 't, 'a> {
    ts: &'t Ts<'a>,
    plan: &'p MigrationPlan<'p, 'p>,
    name: String,
}

impl<'p, 't, 'a> MigrationClass<'p, 't, 'a> {
    pub(crate) fn new(ts: &'t Ts<'a>, plan: &'p MigrationPlan<'p, 'p>) -> Self {
        let name = Symbol::Migration(
            plan.newer_protocol.protocol,
            plan.older_protocol.version.major,
        )
        .to_pascal();

        Self { ts, plan, name }
    }

    pub(crate) fn declaration(&self) -> Statement<'a> {
        let ts = self.ts;
        let protocol = &self.plan.newer_protocol.protocol.name;
        let older = self.plan.older_protocol.version.major;
        let mut elements = vec![ts.create_constructor(
            Vec::new(),
            vec![ts.create_expression_statement(ts.create_call(
                ts.create_super(),
                vec![
                    ts.create_path(&format!("{OLDER}.{protocol}")),
                    ts.create_path(&format!("{NEWER}.{protocol}")),
                ],
            ))],
        )];

        for migration in &self.plan.messages {
            elements.extend(self.generate_methods(migration));
        }

        elements.extend([
            self.create_type_reference(true),
            self.create_type_reference(false),
            self.rewrite(),
        ]);
        elements.extend(
            self.create_conversions()
                .generate_methods(&self.plan.resolve_conversions()),
        );

        let docs = ts.attach_doc(format!(
            "Rewrites what clients of `{protocol}` {older}.x send and are sent, between {older}.x and {}.x: a method for each segment of a message both majors have, with a body when their fields, variants and members pair up by name or `renames`.",
            older + 1
        ));

        ts.create_class(
            docs,
            &self.name,
            true,
            Some((
                ts.create_id(MIGRATION),
                vec![
                    ts.create_typeof(&format!("{OLDER}.{protocol}")),
                    ts.create_typeof(&format!("{NEWER}.{protocol}")),
                ],
            )),
            elements,
        )
    }

    fn create_conversions(&self) -> TsMigrationBuilder<'_, 'a> {
        TsMigrationBuilder::new(self.ts, &self.plan.types, OLDER, NEWER)
    }

    fn generate_types(&self, newer: bool) -> TsTypeMapper<'t, 'a> {
        TsTypeMapper::new(self.ts).with_namespace(if newer { NEWER } else { OLDER })
    }

    fn create_message_path(newer: bool, plan: &MessagePlan<'_>) -> String {
        format!(
            "{}.{}",
            if newer { NEWER } else { OLDER },
            plan.message.name
        )
    }

    fn generate_methods(&self, migration: &MessageMigration<'_, '_>) -> Vec<ClassElement<'a>> {
        let ts = self.ts;
        let message = migration.message;
        let from_newer = message.direction.is_from_newer();
        let name = Symbol::Migrate(migration.newer.message, MessageSegment::Message)
            .name()
            .to_camel();
        let from_type = ts.create_type(
            &Self::create_message_path(from_newer, message.from),
            Vec::new(),
        );
        let to_path = Self::create_message_path(!from_newer, message.to);
        let conversions = self.create_conversions();
        let mut methods = vec![if message.automatic {
            let target_fields = MigrationPlan::collect_fields(message.to);
            let properties = conversions.convert_properties(
                message.direction,
                &MigrationPlan::collect_fields(message.from),
                &target_fields,
                MESSAGE,
            );
            let parameter = if message.from.message.fields.is_empty() {
                UNUSED_MESSAGE
            } else {
                MESSAGE
            };
            ts.create_method(
                SPAN,
                &name,
                vec![Parameter::new(parameter, from_type)],
                ts.create_type(&to_path, Vec::new()),
                vec![ts.create_return(Some(conversions.construct(
                    &to_path,
                    !target_fields.is_empty(),
                    properties,
                )))],
                ModifierContainer::NONE,
            )
        } else {
            ts.create_abstract_method(
                &name,
                vec![Parameter::new(MESSAGE, from_type)],
                ts.create_type(&to_path, Vec::new()),
            )
        }];

        for (segment, rewrite) in &migration.segments {
            let rewrite = *rewrite;
            let name = Symbol::Migrate(migration.newer.message, *segment)
                .name()
                .to_camel();
            let from_type = self
                .generate_types(rewrite.direction.is_from_newer())
                .map_type(rewrite.from);
            let to_type = self
                .generate_types(!rewrite.direction.is_from_newer())
                .map_type(rewrite.to);

            methods.push(if rewrite.automatic {
                ts.create_method(
                    SPAN,
                    &name,
                    vec![Parameter::new(VALUE, from_type)],
                    to_type,
                    vec![ts.create_return(Some(conversions.convert(
                        rewrite.direction,
                        rewrite.from,
                        rewrite.to,
                        &|| ts.create_id(VALUE),
                    )))],
                    ModifierContainer::NONE,
                )
            } else {
                ts.create_abstract_method(&name, vec![Parameter::new(VALUE, from_type)], to_type)
            });
        }

        methods
    }

    fn create_type_reference(&self, older: bool) -> ClassElement<'a> {
        let ts = self.ts;
        let mut body: Vec<Statement<'a>> = self
            .plan
            .messages
            .iter()
            .map(|migration| {
                let (from, to) = if older {
                    (
                        Self::create_message_path(true, migration.newer),
                        Self::create_message_path(false, migration.older),
                    )
                } else {
                    (
                        Self::create_message_path(false, migration.older),
                        Self::create_message_path(true, migration.newer),
                    )
                };

                ts.create_if(
                    ts.create_binary(
                        ts.create_id(TYPE),
                        BinaryOperator::StrictEquality,
                        ts.create_path(&from),
                    ),
                    vec![ts.create_return(Some(ts.create_path(&to)))],
                    None,
                )
            })
            .collect();

        body.push(ts.create_return(Some(ts.create_undefined_literal())));

        ts.create_method(
            SPAN,
            if older { "olderType" } else { "newerType" },
            vec![Parameter::new(TYPE, ts.create_type(IMESSAGE, Vec::new()))],
            ts.create_union_type(vec![
                ts.create_type(IMESSAGE, Vec::new()),
                ts.create_undefined_type(),
            ]),
            body,
            ModifierContainer::OVERRIDE,
        )
    }

    fn rewrite(&self) -> ClassElement<'a> {
        let ts = self.ts;
        let mut body: Vec<Statement<'a>> = Vec::new();

        for migration in &self.plan.messages {
            let message = migration.message;
            let segments = std::iter::once((MessageSegment::Message, message.direction, None))
                .chain(
                    migration.segments.iter().map(|(segment, rewrite)| {
                        (*segment, rewrite.direction, Some(rewrite.from))
                    }),
                );

            for (segment, direction, from) in segments {
                let from_newer = direction.is_from_newer();
                let class = if from_newer {
                    migration.newer
                } else {
                    migration.older
                };
                let from_type = match from {
                    None => ts.create_type(
                        &Self::create_message_path(from_newer, message.from),
                        Vec::new(),
                    ),
                    Some(from) => self.generate_types(from_newer).map_type(from),
                };
                let matches = ts.create_and(
                    ts.create_binary(
                        ts.create_id(TYPE),
                        BinaryOperator::StrictEquality,
                        ts.create_path(&Self::create_message_path(from_newer, class)),
                    ),
                    ts.create_binary(
                        ts.create_id(SEGMENT),
                        BinaryOperator::StrictEquality,
                        ts.create_path(&format!("{MESSAGE_SEGMENT}.{}", segment.to_pascal())),
                    ),
                );

                body.push(ts.create_if(
                    matches,
                    vec![ts.create_return(Some(ts.create_method_call(
                        ts.create_this(),
                        &Symbol::Migrate(migration.newer.message, segment).name().to_camel(),
                        vec![ts.create_as(ts.create_id(VALUE), from_type)],
                    )))],
                    None,
                ));
            }
        }

        for migration in &self.plan.messages {
            for &segment in &migration.passthrough {
                let up = (migration.message.direction == Direction::Up) != segment.is_response();
                let class = if up { migration.older } else { migration.newer };
                let matches = ts.create_and(
                    ts.create_binary(
                        ts.create_id(TYPE),
                        BinaryOperator::StrictEquality,
                        ts.create_path(&Self::create_message_path(!up, class)),
                    ),
                    ts.create_binary(
                        ts.create_id(SEGMENT),
                        BinaryOperator::StrictEquality,
                        ts.create_path(&format!("{MESSAGE_SEGMENT}.{}", segment.to_pascal())),
                    ),
                );

                body.push(ts.create_if(
                    matches,
                    vec![ts.create_return(Some(ts.create_id(VALUE)))],
                    None,
                ));
            }
        }

        body.push(ts.create_throw(ts.create_method_call(
            ts.create_id(CHANNEL_ERROR),
            UNAVAILABLE_METHOD,
            Vec::new(),
        )));

        ts.create_method(
            SPAN,
            "rewrite",
            vec![
                Parameter::new(SEGMENT, ts.create_type(MESSAGE_SEGMENT, Vec::new())),
                Parameter::new(TYPE, ts.create_type(IMESSAGE, Vec::new())),
                Parameter::new(VALUE, ts.create_unknown_type()),
            ],
            ts.create_unknown_type(),
            body,
            ModifierContainer::OVERRIDE,
        )
    }

    pub(crate) fn generate_imports() -> [(&'static str, bool); 4] {
        [
            (CHANNEL_ERROR, false),
            (MESSAGE_SEGMENT, false),
            (MIGRATION, false),
            (IMESSAGE, true),
        ]
    }
}
