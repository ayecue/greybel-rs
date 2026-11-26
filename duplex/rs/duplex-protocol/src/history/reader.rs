use serde_json::Value as Json;
use typedef_schema::{
    DocumentationRef, Entry, Field, HistoryFileError, ImportResolver, Length, MajorFooter,
    SchemaEntryExtension, SchemaEntryReader, Span, Tag, TagList, TagPlace, TypeCode, TypeRef,
    Version,
};

use super::kinds;
use crate::model::{
    CoreUse, Definition, Flavour, Handshake, HealthCheckSetting, Message, Peer, Protocol, Response,
    ResponseBody, Role, Security, SecurityLevel, Status, Stream, StreamField,
};

#[derive(Default)]
struct ProtocolState {
    docs: DocumentationRef,
    tags: TagList,
    name: String,
    channel: String,
    handshake: Handshake,
    flavours: Vec<Flavour>,
    security: Option<Security>,
    limit: Option<u32>,
    peers: [Option<Peer>; 2],
    messages: Vec<Message>,
}

impl ProtocolState {
    fn finish(mut self) -> Result<Protocol, HistoryFileError> {
        self.messages.sort_by_key(|message| {
            let peer_order = self
                .peers
                .iter()
                .flatten()
                .find(|peer| peer.role == message.receiver)
                .map_or(0, |peer| peer.span.line);

            (peer_order, message.span.line)
        });

        let [client, provider] = self.peers;
        let peers = [
            client.ok_or_else(|| HistoryFileError::reject_entry("client", "a missing peer"))?,
            provider.ok_or_else(|| HistoryFileError::reject_entry("provider", "a missing peer"))?,
        ];

        for message in &mut self.messages {
            message.fields.sort_by_key(|field| field.order);
        }

        Ok(Protocol {
            docs: self.docs,
            tags: self.tags,
            name: self.name,
            channel: self.channel,
            handshake: self.handshake,
            flavours: self.flavours,
            security: self.security,
            limit: self.limit,
            peers,
            messages: self.messages,
            span: Span::default(),
        })
    }

    fn message_mut(&mut self, path: &str) -> Option<&mut Message> {
        let (role, name) = path.split_once('.')?;
        let role = Role::from_keyword(role)?;

        self.messages
            .iter_mut()
            .find(|message| message.receiver == role && message.name == name)
    }
}

pub struct ProtocolEntryReader<'e> {
    entries: &'e [Entry],
    footer: &'e MajorFooter,
    status_footer: &'e MajorFooter,
}

impl<'e> ProtocolEntryReader<'e> {
    #[must_use]
    pub fn new(
        entries: &'e [Entry],
        footer: &'e MajorFooter,
        status_footer: &'e MajorFooter,
    ) -> Self {
        Self {
            entries,
            footer,
            status_footer,
        }
    }

    pub fn read<R: ImportResolver>(
        self,
        version: Version,
        resolver: &mut R,
    ) -> Result<Definition, HistoryFileError> {
        let mut core = None;
        let mut protocol = None;
        let mut state = ProtocolState::default();

        for (entry_index, entry) in self.entries.iter().enumerate() {
            match entry.kind {
                kinds::CORE => {
                    core = Some(CoreUse {
                        version: Version::new(read_u16(entry, 0)?, read_u16(entry, 1)?),
                        span: Span::default(),
                    });
                }
                kinds::PROTOCOL => {
                    read_text(entry, 0)?.clone_into(&mut state.channel);
                    state.docs = docs(self.footer, &entry.path);
                    state.tags = ordinary_tags(self.footer, &entry.path);
                    protocol = Some(());
                }
                kinds::PROTOCOL_SETTINGS => read_protocol_settings(&mut state, entry)?,
                kinds::HANDSHAKE => read_handshake(&mut state.handshake, entry)?,
                kinds::PEER => read_peer(
                    &mut state,
                    self.footer,
                    entry,
                    footer_order(self.footer, &entry.path, entry_index),
                )?,
                kinds::MESSAGE => read_message(
                    &mut state,
                    self.footer,
                    entry,
                    footer_order(self.footer, &entry.path, entry_index),
                )?,
                kinds::MESSAGE_SETTINGS => {
                    let message = state.message_mut(&entry.path).ok_or_else(|| {
                        HistoryFileError::reject_entry(&entry.path, "a missing message")
                    })?;

                    message.timeout = read_optional_u32(entry, 0)?;
                    message.limit = read_optional_u32(entry, 1)?;
                }
                kinds::STREAM => read_stream(&mut state, self.footer, entry)?,
                _ => {}
            }
        }

        let schema = SchemaEntryReader::new(self.entries, self.footer)
            .read_with_extension(resolver, &mut state)?;
        let protocol = protocol.map(|()| state.finish()).transpose()?;
        let version_statuses = decode_statuses(&self.status_footer.extension)?;
        let status = version_statuses
            .iter()
            .find(|(current, _)| *current == version)
            .map(|(_, status)| status.clone())
            .unwrap_or_default();

        Ok(Definition {
            core,
            status,
            version_statuses,
            protocol,
            schema,
        })
    }
}

impl SchemaEntryExtension for ProtocolState {
    fn accept_field(
        &mut self,
        parent: &str,
        field: Field,
    ) -> Result<Option<Field>, HistoryFileError> {
        let Some(message) = self.message_mut(parent) else {
            return Ok(Some(field));
        };

        message.fields.push(field);

        Ok(None)
    }

    fn accept_tag(&mut self, path: &str, tag: &Tag) -> Result<bool, HistoryFileError> {
        if path == "protocol" {
            self.tags.push(tag.clone());

            return Ok(true);
        }

        let Some(message) = self.message_mut(path) else {
            if let Some((parent, _)) = path.rsplit_once('.')
                && let Some(message) = self.message_mut(parent)
                && let Some(field) = message
                    .fields
                    .iter_mut()
                    .find(|field| format!("{parent}.{}", field.name) == path)
            {
                field.tags.push(tag.clone());

                return Ok(true);
            }

            return Ok(false);
        };

        message.tags.push(tag.clone());

        Ok(true)
    }

    fn tag_place(&self, keyword: &str) -> Option<TagPlace> {
        [Protocol::TAG_PLACE, Message::TAG_PLACE]
            .into_iter()
            .find(|place| place.0 == keyword)
            .map(TagPlace::Extension)
    }
}

fn read_protocol_settings(
    state: &mut ProtocolState,
    entry: &Entry,
) -> Result<(), HistoryFileError> {
    read_text(entry, 0)?.clone_into(&mut state.name);
    state.limit = read_optional_u32(entry, 1)?;
    state.security = match entry.attribute(2) {
        Json::Null => None,
        Json::Array(items) => {
            let level = items.first().and_then(Json::as_str).unwrap_or_default();
            let level = SecurityLevel::ALL
                .into_iter()
                .find(|candidate| candidate.keyword() == level)
                .ok_or_else(|| HistoryFileError::reject_entry(&entry.path, "unknown security"))?;
            let is_signed = items.get(1).and_then(Json::as_bool).unwrap_or(false);

            Some(Security { level, is_signed })
        }
        _ => {
            return Err(HistoryFileError::reject_entry(
                &entry.path,
                "invalid security",
            ));
        }
    };
    state.flavours = entry
        .attribute(3)
        .as_array()
        .ok_or_else(|| HistoryFileError::reject_entry(&entry.path, "invalid flavours"))?
        .iter()
        .map(|flavour| read_flavour(&entry.path, flavour))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(())
}

fn read_flavour(path: &str, json: &Json) -> Result<Flavour, HistoryFileError> {
    let items = json
        .as_array()
        .ok_or_else(|| HistoryFileError::reject_entry(path, "invalid flavour"))?;
    let health_check = match items.get(1).unwrap_or(&Json::Null) {
        Json::Null => None,
        Json::String(value) if value == super::entries::HEALTH_CHECK_OFF => {
            Some(HealthCheckSetting::Off)
        }
        Json::Array(values) => Some(HealthCheckSetting::On {
            interval: optional_u32(values.first()),
            unhealthy_threshold: optional_u32(values.get(1)),
            close_threshold: optional_u32(values.get(2)),
        }),
        _ => return Err(HistoryFileError::reject_entry(path, "invalid health check")),
    };

    Ok(Flavour {
        transport: items
            .first()
            .and_then(Json::as_str)
            .unwrap_or_default()
            .to_owned(),
        health_check,
        stream_window: optional_u32(items.get(2)),
        timeout: optional_u32(items.get(3)),
        max_message: optional_u32(items.get(4)),
        span: Span::default(),
    })
}

fn read_handshake(handshake: &mut Handshake, entry: &Entry) -> Result<(), HistoryFileError> {
    let ty = TypeCode::decode(entry.attribute(0))
        .ok_or_else(|| HistoryFileError::reject_entry(&entry.path, "invalid handshake type"))?;
    let payload = match entry.name() {
        "open" => &mut handshake.open,
        "ack" => &mut handshake.ack,
        "refuse" => &mut handshake.refusal,
        _ => {
            return Err(HistoryFileError::reject_entry(
                &entry.path,
                "unknown handshake payload",
            ));
        }
    };

    *payload = Some(ty);

    Ok(())
}

fn read_peer(
    state: &mut ProtocolState,
    footer: &MajorFooter,
    entry: &Entry,
    order: usize,
) -> Result<(), HistoryFileError> {
    let role = Role::from_keyword(&entry.path)
        .ok_or_else(|| HistoryFileError::reject_entry(&entry.path, "unknown role"))?;

    state.peers[usize::from(role.id())] = Some(Peer {
        docs: docs(footer, &entry.path),
        name: read_text(entry, 0)?.to_owned(),
        role,
        span: Span {
            line: order,
            column: 0,
        },
    });

    Ok(())
}

fn read_message(
    state: &mut ProtocolState,
    footer: &MajorFooter,
    entry: &Entry,
    order: usize,
) -> Result<(), HistoryFileError> {
    let (role, name) = entry
        .path
        .split_once('.')
        .ok_or_else(|| HistoryFileError::reject_entry(&entry.path, "invalid message path"))?;
    let receiver = Role::from_keyword(role)
        .ok_or_else(|| HistoryFileError::reject_entry(&entry.path, "unknown role"))?;
    let fallback = u32::try_from(
        state
            .messages
            .iter()
            .filter(|message| message.receiver == receiver)
            .count(),
    )
    .map_err(|_| HistoryFileError::reject_entry(&entry.path, "too many messages"))?;
    let id = match entry.attribute(1).as_u64() {
        Some(value) => u32::try_from(value)
            .map_err(|_| HistoryFileError::reject_entry(&entry.path, "message id exceeds u32"))?,
        None => fallback,
    };

    state.messages.push(Message {
        docs: docs(footer, &entry.path),
        tags: ordinary_tags(footer, &entry.path),
        name: name.to_owned(),
        previous_name: None,
        id,
        receiver,
        fields: Vec::new(),
        stream: None,
        response: read_response(entry)?,
        timeout: None,
        limit: None,
        span: Span {
            line: order,
            column: 0,
        },
    });

    Ok(())
}

fn read_response(entry: &Entry) -> Result<Option<Response>, HistoryFileError> {
    let Json::Array(items) = entry.attribute(0) else {
        if entry.attribute(0).is_null() {
            return Ok(None);
        }

        return Err(HistoryFileError::reject_entry(
            &entry.path,
            "invalid response",
        ));
    };
    let body = items.first().unwrap_or(&Json::Null);
    let body_items = body
        .as_array()
        .ok_or_else(|| HistoryFileError::reject_entry(&entry.path, "invalid response body"))?;
    let body = match body_items.first().and_then(Json::as_u64) {
        Some(super::entries::VALUE_BODY) => ResponseBody::Value(decode_type(
            body_items.get(1).unwrap_or(&Json::Null),
            &entry.path,
        )?),
        Some(super::entries::STREAM_BODY) => ResponseBody::Stream(read_stream_value(
            body_items.get(1).unwrap_or(&Json::Null),
            &entry.path,
        )?),
        _ => {
            return Err(HistoryFileError::reject_entry(
                &entry.path,
                "unknown response body",
            ));
        }
    };
    let failure = match items.get(1).unwrap_or(&Json::Null) {
        Json::Null => None,
        json => Some(decode_type(json, &entry.path)?),
    };

    Ok(Some(Response { body, failure }))
}

fn read_stream(
    state: &mut ProtocolState,
    footer: &MajorFooter,
    entry: &Entry,
) -> Result<(), HistoryFileError> {
    let parent = entry
        .parent_path()
        .ok_or_else(|| HistoryFileError::reject_entry(&entry.path, "invalid stream path"))?;
    let message = state
        .message_mut(parent)
        .ok_or_else(|| HistoryFileError::reject_entry(&entry.path, "a missing message"))?;

    message.stream = Some(StreamField {
        docs: docs(footer, &entry.path),
        name: entry.name().to_owned(),
        stream: read_stream_value(entry.attribute(0), &entry.path)?,
        span: Span::default(),
    });

    Ok(())
}

fn read_stream_value(json: &Json, path: &str) -> Result<Stream, HistoryFileError> {
    let items = json
        .as_array()
        .ok_or_else(|| HistoryFileError::reject_entry(path, "invalid stream"))?;

    Ok(Stream {
        start: read_optional_type(items.first(), path)?,
        end: read_optional_type(items.get(1), path)?,
        item: decode_type(items.get(2).unwrap_or(&Json::Null), path)?,
        items: Length {
            min: optional_u32(items.get(3)).unwrap_or(0),
            max: optional_u32(items.get(4)),
        },
    })
}

fn decode_type(json: &Json, path: &str) -> Result<TypeRef, HistoryFileError> {
    TypeCode::decode(json).ok_or_else(|| HistoryFileError::reject_entry(path, "invalid type"))
}

fn read_optional_type(
    json: Option<&Json>,
    path: &str,
) -> Result<Option<TypeRef>, HistoryFileError> {
    match json.unwrap_or(&Json::Null) {
        Json::Null => Ok(None),
        json => decode_type(json, path).map(Some),
    }
}

fn read_text(entry: &Entry, index: usize) -> Result<&str, HistoryFileError> {
    entry
        .attribute(index)
        .as_str()
        .ok_or_else(|| HistoryFileError::reject_entry(&entry.path, "expected text"))
}

fn read_u16(entry: &Entry, index: usize) -> Result<u16, HistoryFileError> {
    let value = entry
        .attribute(index)
        .as_u64()
        .ok_or_else(|| HistoryFileError::reject_entry(&entry.path, "expected a number"))?;

    u16::try_from(value)
        .map_err(|_| HistoryFileError::reject_entry(&entry.path, "number exceeds u16"))
}

fn read_optional_u32(entry: &Entry, index: usize) -> Result<Option<u32>, HistoryFileError> {
    match entry.attribute(index) {
        Json::Null => Ok(None),
        Json::Number(number) => number
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .map(Some)
            .ok_or_else(|| HistoryFileError::reject_entry(&entry.path, "number exceeds u32")),
        _ => Err(HistoryFileError::reject_entry(
            &entry.path,
            "expected a number",
        )),
    }
}

fn optional_u32(json: Option<&Json>) -> Option<u32> {
    json.and_then(Json::as_u64)
        .and_then(|value| u32::try_from(value).ok())
}

fn footer_order(footer: &MajorFooter, path: &str, fallback: usize) -> usize {
    footer
        .items
        .iter()
        .position(|item| item.path == path)
        .unwrap_or(fallback)
}

fn docs(footer: &MajorFooter, path: &str) -> DocumentationRef {
    DocumentationRef::from_lines(
        footer
            .items
            .iter()
            .find(|item| item.path == path)
            .map(|item| item.docs.clone())
            .unwrap_or_default(),
    )
}

fn ordinary_tags(footer: &MajorFooter, path: &str) -> TagList {
    TagList::from_tags(
        footer
            .items
            .iter()
            .find(|item| item.path == path)
            .map(|item| {
                item.ordinary_tags
                    .iter()
                    .map(|tag| Tag {
                        name: tag.name.clone(),
                        value: tag.value.clone(),
                        span: Span::default(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    )
}

pub fn encode_statuses(statuses: &[(Version, Status)]) -> Vec<u8> {
    let mut bytes = Vec::new();

    write_varuint(&mut bytes, statuses.len() as u64);
    for (version, status) in statuses {
        write_varuint(&mut bytes, u64::from(version.major));
        write_varuint(&mut bytes, u64::from(version.minor));

        match status {
            Status::Current => write_varuint(&mut bytes, 0),
            Status::Unavailable => write_varuint(&mut bytes, 1),
            Status::Deprecation(message) => {
                write_varuint(&mut bytes, 2);
                write_text(&mut bytes, message);
            }
        }
    }

    bytes
}

pub fn decode_statuses(bytes: &[u8]) -> Result<Vec<(Version, Status)>, HistoryFileError> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }

    let mut offset = 0;
    let count = read_varuint(bytes, &mut offset)?;
    let mut statuses = Vec::new();

    for _ in 0..count {
        let major = read_varuint(bytes, &mut offset)?;
        let minor = read_varuint(bytes, &mut offset)?;
        let version = Version::new(
            u16::try_from(major)
                .map_err(|_| HistoryFileError::reject_entry("footer", "major exceeds u16"))?,
            u16::try_from(minor)
                .map_err(|_| HistoryFileError::reject_entry("footer", "minor exceeds u16"))?,
        );
        let status = match read_varuint(bytes, &mut offset)? {
            0 => Status::Current,
            1 => Status::Unavailable,
            2 => Status::Deprecation(read_footer_text(bytes, &mut offset)?),
            _ => return Err(HistoryFileError::reject_entry("footer", "unknown status")),
        };

        statuses.push((version, status));
    }

    if offset != bytes.len() {
        return Err(HistoryFileError::reject_entry(
            "footer",
            "bytes follow statuses",
        ));
    }

    Ok(statuses)
}

fn write_varuint(bytes: &mut Vec<u8>, mut value: u64) {
    loop {
        let mut byte = (value & 0x7f) as u8;

        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }

        bytes.push(byte);
        if value == 0 {
            break;
        }
    }
}

fn read_varuint(bytes: &[u8], offset: &mut usize) -> Result<u64, HistoryFileError> {
    let mut value = 0_u64;

    for index in 0..10 {
        let byte = *bytes
            .get(*offset)
            .ok_or_else(|| HistoryFileError::reject_entry("footer", "truncated varuint"))?;

        *offset += 1;
        value |= u64::from(byte & 0x7f) << (index * 7);
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }

    Err(HistoryFileError::reject_entry(
        "footer",
        "varuint exceeds ten bytes",
    ))
}

fn write_text(bytes: &mut Vec<u8>, text: &str) {
    write_varuint(bytes, text.len() as u64);
    bytes.extend_from_slice(text.as_bytes());
}

fn read_footer_text(bytes: &[u8], offset: &mut usize) -> Result<String, HistoryFileError> {
    let length = read_varuint(bytes, offset)?;
    let length = usize::try_from(length)
        .map_err(|_| HistoryFileError::reject_entry("footer", "text length exceeds usize"))?;
    let end = offset
        .checked_add(length)
        .ok_or_else(|| HistoryFileError::reject_entry("footer", "text length overflow"))?;
    let text = bytes
        .get(*offset..end)
        .ok_or_else(|| HistoryFileError::reject_entry("footer", "truncated text"))?;

    *offset = end;

    std::str::from_utf8(text)
        .map(str::to_owned)
        .map_err(|_| HistoryFileError::reject_entry("footer", "status text is not UTF-8"))
}
