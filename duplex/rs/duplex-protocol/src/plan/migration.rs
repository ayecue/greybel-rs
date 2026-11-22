use typedef_schema::{
    DefinitionError, Direction, Field, Renamable, Rewrite, Span, TypeConversion, TypeMigration,
    TypeShape,
};

use super::{MessagePlan, Plan, ProtocolPlan};
use crate::model::{Message, Role};
use crate::names::MessageSegment;

/// An error planning the migration between two majors.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum MigrationPlanError {
    #[error("a migration needs both majors to declare a protocol")]
    NoProtocol,
    #[error(
        "the handshake's `{0}` payload differs between the majors; providers read and write it in their own major's format, so it can't change between majors a migration connects"
    )]
    HandshakeMismatch(&'static str),
    #[error(transparent)]
    Renames(#[from] DefinitionError),
}

/// Migration plan for consecutive protocol majors.
#[derive(Debug, Clone)]
pub struct MigrationPlan<'p, 'd> {
    pub older: &'p Plan<'d>,
    pub newer: &'p Plan<'d>,
    pub older_protocol: &'p ProtocolPlan<'d>,
    pub newer_protocol: &'p ProtocolPlan<'d>,
    /// How the types of the two majors convert.
    pub types: TypeMigration<'d>,
    /// Migrations for messages shared by both majors.
    pub messages: Vec<MessageMigration<'p, 'd>>,
}

/// Conversions for a shared message and its segments.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageMigration<'p, 'd> {
    pub older: &'p MessagePlan<'d>,
    pub newer: &'p MessagePlan<'d>,
    /// Conversion of the message's fields.
    pub message: Rewrite<&'p MessagePlan<'d>>,
    /// Conversions for other value segments shared by both majors.
    pub segments: Vec<(MessageSegment, Rewrite<&'p TypeShape<'d>>)>,
    /// Shared structural segments forwarded unchanged.
    pub passthrough: Vec<MessageSegment>,
}

impl<'p, 'd> MessageMigration<'p, 'd> {
    #[must_use]
    pub fn find_segment(&self, segment: MessageSegment) -> Option<&Rewrite<&'p TypeShape<'d>>> {
        self.segments
            .iter()
            .find(|(of, _)| *of == segment)
            .map(|(_, rewrite)| rewrite)
    }
}

impl Renamable for Message {
    fn name(&self) -> &str {
        &self.name
    }

    fn renames(&self) -> Option<&str> {
        self.renames.as_deref()
    }

    fn span(&self) -> Span {
        self.span
    }
}

impl<'p, 'd> MigrationPlan<'p, 'd> {
    /// Builds a migration plan for two protocol majors.
    ///
    /// # Errors
    ///
    /// Returns an error if either major lacks a protocol, a handshake payload changed, or a `renames` names nothing
    /// of the older major.
    pub fn of(older: &'p Plan<'d>, newer: &'p Plan<'d>) -> Result<Self, MigrationPlanError> {
        let (Some(older_protocol), Some(newer_protocol)) =
            (older.protocol.as_ref(), newer.protocol.as_ref())
        else {
            return Err(MigrationPlanError::NoProtocol);
        };
        let types = TypeMigration::new(older.layout.schema(), newer.layout.schema())?;
        let messages = older_protocol
            .messages
            .iter()
            .filter_map(|older| {
                let newer = Self::find_newer_message(newer_protocol, older)?;

                Some(Self::plan_message(&types, older, newer))
            })
            .collect();
        let plan = Self {
            older,
            newer,
            older_protocol,
            newer_protocol,
            types,
            messages,
        };

        plan.verify_handshake()?;

        Ok(plan)
    }

    fn find_newer_message(
        protocol: &'p ProtocolPlan<'d>,
        older: &MessagePlan<'d>,
    ) -> Option<&'p MessagePlan<'d>> {
        protocol.messages.iter().find(|newer| {
            newer.message.receiver == older.message.receiver
                && newer.message.previous_name() == older.message.name
        })
    }

    fn plan_message(
        types: &TypeMigration<'d>,
        older: &'p MessagePlan<'d>,
        newer: &'p MessagePlan<'d>,
    ) -> MessageMigration<'p, 'd> {
        let direction = match older.message.receiver {
            Role::Provider => Direction::Up,
            Role::Client => Direction::Down,
        };
        let segments = MessageSegment::ALL
            .into_iter()
            .filter_map(|segment| {
                let (older, newer) = (older.find_segment(segment)?, newer.find_segment(segment)?);
                let direction = if segment.is_response() {
                    direction.reverse()
                } else {
                    direction
                };
                let rewrite = Rewrite::new(direction, older, newer, false);

                Some((
                    segment,
                    Rewrite {
                        automatic: types.is_convertible(direction, rewrite.from, rewrite.to),
                        ..rewrite
                    },
                ))
            })
            .collect();
        let passthrough = MessageSegment::ALL
            .into_iter()
            .filter(|&segment| {
                older.has_segment(segment)
                    && newer.has_segment(segment)
                    && older.find_segment(segment).is_none()
                    && newer.find_segment(segment).is_none()
                    && segment != MessageSegment::Message
            })
            .collect();
        let message = Rewrite::new(direction, older, newer, false);
        let automatic = types.is_convertible_fields(
            direction,
            &Self::collect_fields(message.from),
            &Self::collect_fields(message.to),
        );

        MessageMigration {
            older,
            newer,
            message: Rewrite {
                automatic,
                ..message
            },
            segments,
            passthrough,
        }
    }

    /// The fields of `message`'s body.
    #[must_use]
    pub fn collect_fields(message: &MessagePlan<'d>) -> Vec<&'d Field> {
        message.message.fields.iter().collect()
    }

    /// The conversions of declared types that the automatic rewrites of messages and segments use.
    #[must_use]
    pub fn resolve_conversions(&self) -> Vec<TypeConversion<'d>> {
        [Direction::Up, Direction::Down]
            .into_iter()
            .flat_map(|direction| {
                let (source, target) = (
                    self.types.resolve_source(direction),
                    self.types.resolve_target(direction),
                );
                let mut roots: Vec<(TypeShape<'d>, TypeShape<'d>)> = Vec::new();

                for migration in &self.messages {
                    let message = &migration.message;

                    if message.direction == direction && message.automatic {
                        let alignment = TypeMigration::pair_fields(
                            direction,
                            &Self::collect_fields(message.from),
                            &Self::collect_fields(message.to),
                        );

                        roots.extend(alignment.pairs.into_iter().map(|(from, to)| {
                            (source.resolve_shape(&from.ty), target.resolve_shape(&to.ty))
                        }));
                    }

                    roots.extend(
                        migration
                            .segments
                            .iter()
                            .filter(|(_, rewrite)| {
                                rewrite.direction == direction && rewrite.automatic
                            })
                            .map(|(_, rewrite)| (rewrite.from.clone(), rewrite.to.clone())),
                    );
                }

                self.types
                    .resolve_conversions(direction, roots.iter().map(|(from, to)| (from, to)))
            })
            .collect()
    }

    fn verify_handshake(&self) -> Result<(), MigrationPlanError> {
        let (older, newer) = (self.older_protocol, self.newer_protocol);
        let payloads = [
            ("open", &older.open, &newer.open),
            ("ack", &older.ack, &newer.ack),
            ("refuse", &older.refusal, &newer.refusal),
        ];

        for (payload, older, newer) in payloads {
            let identical = match (older, newer) {
                (None, None) => true,
                (Some(older), Some(newer)) => self.types.is_identical(older, newer),
                _ => false,
            };

            if !identical {
                return Err(MigrationPlanError::HandshakeMismatch(payload));
            }
        }

        Ok(())
    }
}
