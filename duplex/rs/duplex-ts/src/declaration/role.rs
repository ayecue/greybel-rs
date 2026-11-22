use duplex_protocol::{MessagePlan, MessageSegment, Role, RolePlan, Symbol};
use oxc_ast::ast::{Statement, TSType};
use oxc_span::SPAN;
use typedef_ts::{ModifierContainer, Parameter, Ts, TypeParameter};

use super::handshake::HandshakeClass;
use super::message::MessageClass;

const ROUTER: &str = "Router";
const CHANNEL: &str = "Channel";
const NEXT: &str = "Next";
const INBOUND: &str = "Inbound";
const REPLY: &str = "Reply";
const ROUTED: &str = "Routed";
const ROUTED_MESSAGE: &str = "M";
const PROMISE: &str = "Promise";
const DRIVER: &str = "Driver";
const TRANSPORT: &str = "Transport";
const CHANNEL_OPTIONS: &str = "ChannelOptions";
const ROUTE_CONTEXT: &str = "RouteContext";
const INCOMING_STREAM: &str = "IncomingStream";
const RESPONSE_WRITER: &str = "ResponseWriter";

pub(crate) struct RoleDeclarationBuilder<'p, 't, 'a> {
    ts: &'t Ts<'a>,
    plan: RolePlan<'p, 'p>,
}

impl<'p, 't, 'a> RoleDeclarationBuilder<'p, 't, 'a> {
    pub(crate) fn new(ts: &'t Ts<'a>, plan: RolePlan<'p, 'p>) -> Self {
        Self { ts, plan }
    }

    pub(crate) fn declarations(&self) -> Vec<Statement<'a>> {
        vec![self.router(), self.channel()]
    }

    fn member(&self) -> String {
        format!(
            "{}.{}",
            Symbol::Peers(self.plan.protocol()).to_pascal(),
            self.plan.local().name
        )
    }

    fn peer_arguments(&self) -> Vec<TSType<'a>> {
        vec![
            self.ts.create_typeof(&self.plan.protocol().name),
            self.ts.create_type(&self.member(), Vec::new()),
        ]
    }

    fn create_base(
        &self,
        base: &str,
    ) -> (oxc_ast::ast::Expression<'a>, Vec<oxc_ast::ast::TSType<'a>>) {
        (self.ts.create_id(base), self.peer_arguments())
    }

    fn create_routed_message_type(ts: &Ts<'a>) -> TSType<'a> {
        ts.create_type(ROUTED_MESSAGE, Vec::new())
    }

    fn create_output_type(ts: &Ts<'a>, message: &MessagePlan<'_>) -> TSType<'a> {
        MessageClass::create_segment_type(ts, message, MessageSegment::ResponseEnd)
    }

    fn create_items_type(ts: &Ts<'a>, message: &MessagePlan<'_>) -> TSType<'a> {
        ts.create_type(
            INCOMING_STREAM,
            vec![
                MessageClass::create_segment_type(ts, message, MessageSegment::MessageEnd),
                MessageClass::create_segment_type(ts, message, MessageSegment::MessageItem),
            ],
        )
    }

    fn create_stream_type(ts: &Ts<'a>, message: &MessagePlan<'_>) -> TSType<'a> {
        ts.create_type(
            RESPONSE_WRITER,
            vec![
                MessageClass::create_segment_type(ts, message, MessageSegment::ResponseStart),
                MessageClass::create_segment_type(ts, message, MessageSegment::ResponseItem),
            ],
        )
    }

    fn router(&self) -> Statement<'a> {
        let ts = self.ts;
        let peer = self.plan.local();
        let next = |output| Parameter::new("next", ts.create_type(NEXT, vec![output]));
        let mut elements: Vec<_> = self
            .plan
            .collect_inbound_messages()
            .map(|message| {
                let output = || Self::create_output_type(ts, message);
                let mut parameters = vec![Parameter::new(
                    "message",
                    ts.create_type(&message.message.name, Vec::new()),
                )];

                if message.stream.is_some() {
                    parameters.push(Parameter::new(
                        "_items",
                        Self::create_items_type(ts, message),
                    ));
                }

                if message.response_stream().is_some() {
                    parameters.push(Parameter::new(
                        "_stream",
                        Self::create_stream_type(ts, message),
                    ));
                }

                parameters.push(next(output()));
                if message.has_response() {
                    parameters.push(Parameter::new(
                        "_context",
                        ts.create_type(ROUTE_CONTEXT, Vec::new()),
                    ));
                }

                ts.create_method(
                    SPAN,
                    &Symbol::Handler(message.message).name().to_camel(),
                    parameters,
                    ts.create_union_type(vec![output(), ts.create_type(PROMISE, vec![output()])]),
                    vec![ts.create_return(Some(ts.create_call(ts.create_id("next"), Vec::new())))],
                    ModifierContainer::NONE,
                )
            })
            .collect();
        let context = |property: &str| ts.create_member(ts.create_id("context"), property);
        let cases = self
            .plan
            .collect_inbound_messages()
            .map(|message| {
                let name = &message.message.name;
                let mut arguments =
                    vec![ts.create_as(ts.create_id("message"), ts.create_type(name, Vec::new()))];

                if message.stream.is_some() {
                    arguments.push(ts.create_as(
                        context("incomingStream"),
                        Self::create_items_type(ts, message),
                    ));
                }

                if message.response_stream().is_some() {
                    arguments.push(ts.create_as(
                        context("responseWriter"),
                        Self::create_stream_type(ts, message),
                    ));
                }

                arguments.push(ts.create_as(
                    ts.create_id("next"),
                    ts.create_type(NEXT, vec![Self::create_output_type(ts, message)]),
                ));
                if message.has_response() {
                    arguments.push(ts.create_id("context"));
                }

                let handle = ts.create_method_call(
                    ts.create_this(),
                    &Symbol::Handler(message.message).name().to_camel(),
                    arguments,
                );
                let routed = ts.create_type(ROUTED, vec![Self::create_routed_message_type(ts)]);

                (
                    ts.create_member(ts.create_id(name), "id"),
                    vec![ts.create_return(Some(ts.create_as(handle, routed)))],
                )
            })
            .collect::<Vec<_>>();
        let forward = ts.create_return(Some(ts.create_call(ts.create_id("next"), Vec::new())));
        let context_name = if self
            .plan
            .collect_inbound_messages()
            .any(duplex_protocol::MessagePlan::has_response)
        {
            "context"
        } else {
            "_context"
        };
        let (type_id, message, body) = if cases.is_empty() {
            ("_typeId", "_message", vec![forward])
        } else {
            (
                "typeId",
                "message",
                vec![ts.create_switch(ts.create_id("typeId"), cases, vec![forward])],
            )
        };

        elements.extend(self.open_methods());
        elements.push(ts.create_generic_method(
            "route",
            vec![TypeParameter {
                name: ROUTED_MESSAGE,
                constraint: ts.create_type(INBOUND, self.peer_arguments()),
            }],
            vec![
                Parameter::new(type_id, ts.create_number_type()),
                Parameter::new(message, Self::create_routed_message_type(ts)),
                next(ts.create_type(REPLY, vec![Self::create_routed_message_type(ts)])),
                Parameter::new(context_name, ts.create_type(ROUTE_CONTEXT, Vec::new())),
            ],
            ts.create_type(ROUTED, vec![Self::create_routed_message_type(ts)]),
            body,
            ModifierContainer::OVERRIDE,
        ));

        let docs = ts.attach_doc(format!(
            "Routes messages handled by the {} `{}`. Override a message method to handle it, or call `next()` to forward it.",
            self.plan.role.keyword(),
            peer.name
        ));

        ts.create_class(
            docs,
            &Symbol::Router(peer).to_pascal(),
            true,
            Some(self.create_base(ROUTER)),
            elements,
        )
    }

    fn open_methods(&self) -> Vec<oxc_ast::ast::ClassElement<'a>> {
        let ts = self.ts;
        let plan = self.plan.plan;

        if self.plan.role != Role::Provider || !plan.protocol.handshake.is_declared() {
            return Vec::new();
        }

        let open = || HandshakeClass::generate_payload(ts, plan.open.as_ref());
        let ack = || HandshakeClass::generate_payload(ts, plan.ack.as_ref());
        let on_connect = ts.create_abstract_method(
            "onConnect",
            vec![Parameter::new("open", open())],
            ts.create_union_type(vec![ack(), ts.create_type(PROMISE, vec![ack()])]),
        );
        let route_open = ts.create_method(
            SPAN,
            "routeOpen",
            vec![
                Parameter::new("open", open()),
                Parameter::new("_next", ts.create_type(NEXT, vec![ack()])),
            ],
            ts.create_union_type(vec![ack(), ts.create_type(PROMISE, vec![ack()])]),
            vec![ts.create_return(Some(ts.create_method_call(
                ts.create_this(),
                "onConnect",
                vec![ts.create_id("open")],
            )))],
            ModifierContainer::OVERRIDE,
        );

        vec![on_connect, route_open]
    }

    fn channel(&self) -> Statement<'a> {
        let ts = self.ts;
        let peer = self.plan.local();
        let protocol = &self.plan.protocol().name;
        let action = match self.plan.role {
            Role::Client => "connect to its provider",
            Role::Provider => "listen for its client",
        };
        let docs = ts.attach_doc(format!(
            "The {} `{}` for `{protocol}` uses a transport or driver transport to {action}.",
            self.plan.role.keyword(),
            peer.name
        ));
        let opens = self.plan.role == Role::Client && self.plan.plan.open.is_some();
        let transport = ts.create_union_type(vec![
            ts.create_type(TRANSPORT, Vec::new()),
            ts.create_type(DRIVER, Vec::new()),
        ]);
        let mut parameters = vec![Parameter::new("transport", transport)];
        let mut arguments = vec![
            ts.create_id("transport"),
            ts.create_id(protocol),
            ts.create_path(&self.member()),
        ];

        if opens {
            parameters.push(Parameter::new(
                "open",
                HandshakeClass::generate_payload(ts, self.plan.plan.open.as_ref()),
            ));
        }

        parameters.push(Parameter::optional(
            "options",
            ts.create_type(CHANNEL_OPTIONS, Vec::new()),
        ));
        arguments.push(ts.create_id("options"));
        if opens {
            arguments.push(ts.create_id("open"));
        }

        let constructor = ts.create_constructor(
            parameters,
            vec![ts.create_expression_statement(ts.create_call(ts.create_super(), arguments))],
        );

        ts.create_class(
            docs,
            &Symbol::Channel(peer).to_pascal(),
            false,
            Some(self.create_base(CHANNEL)),
            vec![constructor],
        )
    }
}
