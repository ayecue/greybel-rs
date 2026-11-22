use std::collections::BTreeSet;

use duplex_protocol::{MessagePlan, MessageSegment, Plan, Role, RolePlan, Symbol};
use oxc_ast::ast::Statement;
use typecast_binary_layout::TypeContent;
use typecast_ts::{ENCODE_ERROR, ENCODE_FAILURE};
use typedef_schema::TypeShape;
use typedef_ts::{BODY_KEY, FIELD_TAGS_TYPE, Import, MEMBER_TAGS_TYPE, TAG_TYPE, Ts};

use super::{Content, Module};
use crate::declaration::{MigrationClass, NEWER, OLDER};

const MESSAGE: &str = "Message";
const PATTERN: &str = "Pattern";
const TYPEDEF_CORE: &str = "typedef-core";
const TYPECAST_BINARY: &str = "typecast-binary";
const BINARY_READER: &str = "BinaryReader";
const BINARY_WRITER: &str = "BinaryWriter";
/// Names of typecast-binary's runtime that generated codecs use.
const TYPECAST_NAMES: [&str; 4] = [BINARY_READER, BINARY_WRITER, ENCODE_ERROR, ENCODE_FAILURE];
/// Names of typedef-core's runtime that generated declarations use.
const TYPEDEF_NAMES: [&str; 5] = [
    TAG_TYPE,
    BODY_KEY,
    FIELD_TAGS_TYPE,
    MEMBER_TAGS_TYPE,
    PATTERN,
];

impl Module<'_> {
    pub(super) fn collect_core_imports(&self, plan: &Plan<'_>) -> Vec<Import> {
        let mut core = Vec::new();

        if self.declares_types() || self.declares_protocol() {
            core.extend([Import::value(BINARY_READER), Import::value(BINARY_WRITER)]);
            if !plan.layout.requirements().patterns().is_empty() {
                core.push(Import::value(PATTERN));
            }
        }

        let messages = self.declares_protocol()
            && plan
                .protocol
                .as_ref()
                .is_some_and(|protocol| !protocol.messages.is_empty());
        let declares = |is: fn(&TypeContent<'_>) -> bool| {
            self.declares_types() && plan.layout.types().iter().any(|plan| is(&plan.content))
        };
        let fields = messages
            || declares(|content| {
                matches!(content, TypeContent::Struct(_) | TypeContent::Union(_))
            });
        let members = declares(|content| matches!(content, TypeContent::Enumeration(_)));

        if fields || members {
            core.push(Import::type_only(TAG_TYPE));
        }

        if fields {
            core.push(Import::value(BODY_KEY));
            core.push(Import::type_only(FIELD_TAGS_TYPE));
        }

        if members {
            core.push(Import::type_only(MEMBER_TAGS_TYPE));
        }

        if self.declares_types() && Self::has_gated_items(plan) {
            core.extend([Import::value(ENCODE_ERROR), Import::value(ENCODE_FAILURE)]);
        }

        if let Some(protocol) = plan.protocol.as_ref().filter(|_| self.declares_protocol()) {
            let messages = &protocol.messages;

            if !messages.is_empty() {
                core.push(Import::value(MESSAGE));
            }

            let any = |has: fn(&MessagePlan<'_>) -> bool| messages.iter().any(has);

            if any(|message| message.response_value().is_some()) {
                core.push(Import::type_only("ValueResponse"));
            }

            if any(|message| message.response_stream().is_some()) {
                core.push(Import::type_only("StreamResponse"));
            }

            if any(|message| message.stream.is_some()) {
                core.push(Import::type_only("StreamExchange"));
            }

            if protocol
                .collect_inbound_messages(Role::Client)
                .next()
                .is_some()
            {
                core.push(Import::value("Capabilities"));
            }
        }

        if let (Content::Role(role), Some(protocol)) = (self.content, &plan.protocol) {
            core.extend([
                Import::value("Channel"),
                Import::value("Router"),
                Import::type_only("ChannelOptions"),
                Import::type_only("Driver"),
                Import::type_only("Transport"),
                Import::type_only("Inbound"),
                Import::type_only("Next"),
                Import::type_only("Reply"),
                Import::type_only("RouteContext"),
                Import::type_only("Routed"),
            ]);

            let inbound_messages: Vec<_> = protocol
                .select_role(role)
                .collect_inbound_messages()
                .collect();

            if inbound_messages
                .iter()
                .any(|message| message.stream.is_some())
            {
                core.push(Import::type_only("IncomingStream"));
            }

            if inbound_messages
                .iter()
                .any(|message| message.response_stream().is_some())
            {
                core.push(Import::type_only("ResponseWriter"));
            }
        }

        let values: Vec<String> = core
            .iter()
            .filter(|import| !import.type_only)
            .map(|import| import.name.clone())
            .collect();

        core.retain(|import| !import.type_only || !values.contains(&import.name));

        core
    }

    pub(super) fn has_gated_items(plan: &Plan<'_>) -> bool {
        plan.layout.types().iter().any(|plan| match &plan.content {
            TypeContent::Struct(_) => false,
            TypeContent::Union(variants) => variants.iter().any(|variant| variant.since > 0),
            TypeContent::Enumeration(members) => members.iter().any(|member| member.since > 0),
        })
    }

    pub(super) fn generate_imports<'t>(&self, ts: &Ts<'t>, plan: &Plan<'_>) -> Vec<Statement<'t>> {
        if let Some(migration) = self.migration {
            let core = MigrationClass::generate_imports()
                .into_iter()
                .map(|(name, type_only)| {
                    if type_only {
                        Import::type_only(name)
                    } else {
                        Import::value(name)
                    }
                })
                .collect();

            return vec![
                ts.create_import(core, self.core),
                ts.create_namespace_import(OLDER, migration.older_module),
                ts.create_namespace_import(NEWER, migration.newer_module),
            ];
        }

        let (typedef, core): (Vec<Import>, Vec<Import>) = self
            .collect_core_imports(plan)
            .into_iter()
            .partition(|import| TYPEDEF_NAMES.contains(&import.name.as_str()));
        let (typecast, core): (Vec<Import>, Vec<Import>) = core
            .into_iter()
            .partition(|import| TYPECAST_NAMES.contains(&import.name.as_str()));
        let mut imports = Vec::new();

        for (names, source) in [
            (core, self.core),
            (typecast, TYPECAST_BINARY),
            (typedef, TYPEDEF_CORE),
        ] {
            if !names.is_empty() {
                imports.push(ts.create_import(names, source));
            }
        }

        if let Some(types) = self.types.filter(|_| self.declares_protocol())
            && !plan.layout.types().is_empty()
        {
            let type_names = plan
                .layout
                .types()
                .iter()
                .map(|plan| Import::value(plan.name()))
                .collect();

            imports.push(ts.create_import(type_names, types));
        }

        if let (Content::Role(role), Some(source), Some(protocol)) =
            (self.content, self.protocol, &plan.protocol)
        {
            imports
                .push(ts.create_import(Self::collect_imports(protocol.select_role(role)), source));
            imports.push(ts.create_export_all(source));
        }

        imports
    }

    pub(super) fn collect_imports(plan: RolePlan<'_, '_>) -> Vec<Import> {
        let protocol = plan.protocol();
        let mut type_names = BTreeSet::new();
        let mut names = vec![protocol.name.clone(), Symbol::Peers(protocol).to_pascal()];
        let handshake = match plan.role {
            Role::Client => vec![&plan.plan.open],
            Role::Provider => vec![&plan.plan.open, &plan.plan.ack],
        };

        for payload in handshake.into_iter().flatten() {
            Self::collect_type_names(payload, &mut type_names);
        }

        for message in plan.collect_inbound_messages() {
            names.push(message.message.name.clone());
            for segment in MessageSegment::ALL {
                if let Some(shape) = message
                    .find_segment(segment)
                    .filter(|_| segment != MessageSegment::Failure)
                {
                    Self::collect_type_names(shape, &mut type_names);
                }
            }
        }

        names.extend(type_names.into_iter().map(str::to_owned));

        names.into_iter().map(Import::value).collect()
    }

    pub(super) fn collect_type_names<'d>(
        shape: &TypeShape<'d>,
        type_names: &mut BTreeSet<&'d str>,
    ) {
        match shape {
            TypeShape::List(item, _) | TypeShape::Nullable(item) => {
                Self::collect_type_names(item, type_names);
            }
            TypeShape::Record { key, value, .. } => {
                Self::collect_type_names(key, type_names);
                Self::collect_type_names(value, type_names);
            }
            TypeShape::Struct(name) | TypeShape::Union(name) | TypeShape::Enumeration(name) => {
                type_names.insert(name);
            }
            TypeShape::Bool
            | TypeShape::Char
            | TypeShape::String(_)
            | TypeShape::Bytes(_)
            | TypeShape::Number(..) => {}
        }
    }
}
