use duplex_protocol::{ProtocolPlan, Symbol};
use oxc_ast::ast::{ClassElement, Statement, TSType};
use oxc_span::SPAN;
use typecast_ts::{BinaryMemberBuilder, READER_TYPE, WRITER_TYPE};
use typedef_schema::TypeShape;

const UNUSED_WRITER: &str = "_writer";
const UNUSED_READER: &str = "_reader";

use typecast_ts::BinaryStatementBuilder;
use typedef_ts::{ModifierContainer, Parameter, Ts, TsTypeMapper};

pub(crate) struct HandshakeClass<'p, 't, 'a> {
    ts: &'t Ts<'a>,
    codec: &'t BinaryStatementBuilder<'t, 'a>,
    plan: &'p ProtocolPlan<'p>,
}

impl<'p, 't, 'a> HandshakeClass<'p, 't, 'a> {
    pub(crate) fn new(
        ts: &'t Ts<'a>,
        codec: &'t BinaryStatementBuilder<'t, 'a>,
        plan: &'p ProtocolPlan<'p>,
    ) -> Self {
        Self { ts, codec, plan }
    }

    pub(crate) fn generate_payload(ts: &Ts<'a>, payload: Option<&TypeShape<'_>>) -> TSType<'a> {
        payload.map_or_else(
            || ts.create_undefined_type(),
            |payload| TsTypeMapper::new(ts).map_type(payload),
        )
    }

    pub(crate) fn declaration(&self) -> Statement<'a> {
        let ts = self.ts;
        let protocol = self.plan.protocol;
        let mut elements = Vec::new();

        for (name, value, placeholder, payload) in [
            ("Open", "open", "_open", &self.plan.open),
            ("Ack", "ack", "_ack", &self.plan.ack),
            ("Refusal", "refusal", "_refusal", &self.plan.refusal),
        ] {
            elements.extend(self.generate_methods(name, [value, placeholder], payload.as_ref()));
        }

        let docs = ts.attach_doc(format!(
            "Serializes and deserializes `{}` handshake payloads.",
            protocol.name
        ));

        ts.create_class(
            docs,
            &Symbol::Handshake(protocol).to_pascal(),
            false,
            None,
            elements,
        )
    }

    fn generate_methods(
        &self,
        name: &str,
        [value, placeholder]: [&'static str; 2],
        payload: Option<&TypeShape<'_>>,
    ) -> [ClassElement<'a>; 2] {
        let ts = self.ts;
        let ty = || Self::generate_payload(ts, payload);
        let (write, read, writer, reader, parameter) = match payload {
            Some(payload) => {
                self.codec.reset_locals();

                let write = self.codec.write_value(payload, value);

                self.codec.reset_locals();

                let mut read = self.codec.read_value(payload, value);

                read.push(ts.create_return(Some(ts.create_id(value))));

                (
                    write,
                    read,
                    BinaryMemberBuilder::create_writer_parameter(ts),
                    BinaryMemberBuilder::create_reader_parameter(ts),
                    value,
                )
            }
            None => (
                Vec::new(),
                vec![ts.create_return(Some(ts.create_undefined_literal()))],
                Parameter::new(UNUSED_WRITER, ts.create_type(WRITER_TYPE, Vec::new())),
                Parameter::new(UNUSED_READER, ts.create_type(READER_TYPE, Vec::new())),
                placeholder,
            ),
        };

        [
            ts.create_method(
                SPAN,
                &format!("write{name}"),
                vec![writer, Parameter::new(parameter, ty())],
                ts.create_void_type(),
                write,
                ModifierContainer::STATIC,
            ),
            ts.create_method(
                SPAN,
                &format!("read{name}"),
                vec![reader],
                ty(),
                read,
                ModifierContainer::STATIC,
            ),
        ]
    }
}
