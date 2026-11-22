use typedef_schema::{ComparisonMode, DefinitionError, Span, TypeComparison};

use super::ProtocolAdditionTable;
use crate::model::{Definition, Response, ResponseBody, Role, Stream};

/// Compares a protocol minor version with the previous minor: its core, channel, handshake, messages and the types
/// they use.
pub(crate) struct ProtocolComparison<'a> {
    older: &'a Definition,
    old_additions: &'a ProtocolAdditionTable,
    newer: &'a Definition,
    types: TypeComparison<'a>,
    additions: ProtocolAdditionTable,
}

impl<'a> ProtocolComparison<'a> {
    pub(crate) fn resolve_additions(
        older: &'a Definition,
        old_additions: &'a ProtocolAdditionTable,
        newer: &'a Definition,
        minor: u16,
    ) -> Result<ProtocolAdditionTable, DefinitionError> {
        let mut comparison = Self {
            older,
            old_additions,
            newer,
            types: TypeComparison::new(&older.schema, old_additions.types(), &newer.schema, minor)
                .with_exact_description(
                    "a handshake payload, which peers read before they agree on a minor version",
                ),
            additions: ProtocolAdditionTable::default(),
        };

        comparison.types.compare_imports()?;
        comparison.compare()?;

        let Self {
            types,
            mut additions,
            ..
        } = comparison;

        additions.set_types(types.into_additions());

        Ok(additions)
    }

    fn compare(&mut self) -> Result<(), DefinitionError> {
        let (old_definition, new_definition) = (self.older, self.newer);

        if let (Some(old), Some(new)) = (old_definition.core, new_definition.core)
            && old.version.major != new.version.major
        {
            return Err(DefinitionError::new(
                new.span,
                format!(
                    "uses core {}, a different major than the previous version's core {}",
                    new.version, old.version
                ),
            ));
        }

        match (&old_definition.protocol, &new_definition.protocol) {
            (None, None) => {}
            (Some(old), Some(new)) => {
                if old.channel != new.channel {
                    return Err(DefinitionError::new(
                        new.span,
                        format!("changes the channel from {:?}", old.channel),
                    ));
                }

                let payloads = [
                    ("open", &old.handshake.open, &new.handshake.open),
                    ("ack", &old.handshake.ack, &new.handshake.ack),
                    ("refuse", &old.handshake.refusal, &new.handshake.refusal),
                ];

                for (keyword, old_payload, new_payload) in payloads {
                    match (old_payload, new_payload) {
                        (None, None) => {}
                        (Some(old_payload), Some(new_payload)) => {
                            let what = format!("the `{keyword}` payload");

                            self.types.compare_types(
                                old_payload,
                                new_payload,
                                ComparisonMode::Exact,
                                new.span,
                                &what,
                            )?;
                        }
                        _ => {
                            return Err(DefinitionError::new(
                                new.span,
                                format!("adds or removes the handshake's `{keyword}` payload"),
                            ));
                        }
                    }
                }

                for role in Role::ALL {
                    self.compare_messages(role)?;
                }
            }
            (_, new) => {
                let span = new.as_ref().map_or_else(Span::default, |new| new.span);

                return Err(DefinitionError::new(span, "adds or removes the protocol"));
            }
        }

        self.types.compare_by_name(self.newer.protocol.is_none())
    }

    fn compare_response(
        &mut self,
        old: &Response,
        new: &Response,
        span: Span,
        name: &str,
    ) -> Result<(), DefinitionError> {
        let what = format!("the response of `{name}`");

        match (&old.body, &new.body) {
            (ResponseBody::Value(old), ResponseBody::Value(new)) => {
                self.types
                    .compare_types(old, new, ComparisonMode::Append, span, &what)?;
            }
            (ResponseBody::Stream(old), ResponseBody::Stream(new)) => {
                self.compare_stream(old, new, span, &what)?;
            }
            _ => {
                return Err(DefinitionError::new(
                    span,
                    format!("changes whether `{name}` streams its response"),
                ));
            }
        }

        match (&old.failure, &new.failure) {
            (None, None) => Ok(()),
            (Some(old), Some(new)) => {
                let what = format!("what `{name}` fails with");

                self.types
                    .compare_types(old, new, ComparisonMode::Append, span, &what)
            }
            _ => Err(DefinitionError::new(
                span,
                format!("changes whether `{name}` declares a failure"),
            )),
        }
    }

    fn compare_stream(
        &mut self,
        old: &Stream,
        new: &Stream,
        span: Span,
        what: &str,
    ) -> Result<(), DefinitionError> {
        for (part, verb, old, new) in [
            ("start", "starts", &old.start, &new.start),
            ("end", "ends", &old.end, &new.end),
        ] {
            match (old, new) {
                (None, None) => {}
                (Some(old), Some(new)) => {
                    self.types.compare_types(
                        old,
                        new,
                        ComparisonMode::Append,
                        span,
                        &format!("the {part} of {what}"),
                    )?;
                }
                _ => {
                    return Err(DefinitionError::new(
                        span,
                        format!("changes whether {what} {verb} with a value"),
                    ));
                }
            }
        }

        self.types.compare_types(
            &old.item,
            &new.item,
            ComparisonMode::Append,
            span,
            &format!("the items of {what}"),
        )
    }

    fn compare_messages(&mut self, role: Role) -> Result<(), DefinitionError> {
        let (old_definition, new_definition) = (self.older, self.newer);
        let (Some(old), Some(new)) = (&old_definition.protocol, &new_definition.protocol) else {
            return Ok(());
        };
        let old_messages: Vec<_> = old.collect_inbound_messages(role).collect();
        let new_messages: Vec<_> = new.collect_inbound_messages(role).collect();

        if let Some(old_extra) = old_messages.get(new_messages.len()) {
            return Err(DefinitionError::new(
                new.span,
                format!("removes the message `{}`", old_extra.name),
            ));
        }

        for (old_message, new_message) in old_messages.iter().zip(&new_messages) {
            let span = new_message.span;
            let name = &new_message.name;

            match (&old_message.stream, &new_message.stream) {
                (None, None) => {}
                (Some(old), Some(new)) => {
                    self.compare_stream(
                        &old.stream,
                        &new.stream,
                        span,
                        &format!("the stream of `{name}`"),
                    )?;
                }
                _ => {
                    return Err(DefinitionError::new(
                        span,
                        format!("changes whether `{name}` streams"),
                    ));
                }
            }

            match (&old_message.response, &new_message.response) {
                (None, None) => {}
                (Some(old), Some(new)) => self.compare_response(old, new, span, name)?,
                _ => {
                    return Err(DefinitionError::new(
                        span,
                        format!("changes whether `{name}` has a response"),
                    ));
                }
            }

            self.types.compare_fields(
                &old_message.fields,
                &new_message.fields,
                ComparisonMode::Append,
                span,
            )?;

            let since = self.old_additions.resolve_message_minor(old_message);

            self.additions.set_message(role, new_message.id, since);
        }

        for new_extra in new_messages.iter().skip(old_messages.len()) {
            self.additions
                .set_message(role, new_extra.id, self.types.minor());
        }

        Ok(())
    }
}
