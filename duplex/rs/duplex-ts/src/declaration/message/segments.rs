use duplex_protocol::{MessagePlan, MessageSegment, ResponseBodyPlan};
use oxc_ast::ast::{ClassElement, TSType};
use oxc_span::SPAN;
use typecast_ts::BinaryMemberBuilder;
use typedef_schema::TypeShape;
use typedef_ts::{ModifierContainer, Parameter, Ts, TsTypeMapper};

use super::MessageClass;

const VALUE: &str = "value";
const VALUE_RESPONSE: &str = "ValueResponse";
const STREAM_RESPONSE: &str = "StreamResponse";
const STREAM_EXCHANGE: &str = "StreamExchange";

impl<'p, 't, 'a> MessageClass<'p, 't, 'a> {
    pub(crate) fn create_segment_type(
        ts: &Ts<'a>,
        plan: &MessagePlan<'_>,
        segment: MessageSegment,
    ) -> TSType<'a> {
        plan.find_segment(segment).map_or_else(
            || ts.create_void_type(),
            |shape| TsTypeMapper::new(ts).map_type(shape),
        )
    }

    pub(crate) fn generate_exchange(ts: &Ts<'a>, plan: &MessagePlan<'_>) -> Option<TSType<'a>> {
        let response = plan.response.as_ref()?;
        let segment = |segment| Self::create_segment_type(ts, plan, segment);
        let mut arguments = match &response.body {
            ResponseBodyPlan::Value(_) => vec![segment(MessageSegment::ResponseEnd)],
            ResponseBodyPlan::Stream(_) => vec![
                segment(MessageSegment::ResponseStart),
                segment(MessageSegment::ResponseEnd),
                segment(MessageSegment::ResponseItem),
            ],
        };

        if plan.failure().is_some() {
            arguments.push(segment(MessageSegment::Failure));
        }

        let base = match &response.body {
            ResponseBodyPlan::Value(_) => VALUE_RESPONSE,
            ResponseBodyPlan::Stream(_) => STREAM_RESPONSE,
        };
        let exchange = ts.create_type(base, arguments);

        if plan.stream.is_none() {
            return Some(exchange);
        }

        Some(ts.create_type(
            STREAM_EXCHANGE,
            vec![
                segment(MessageSegment::MessageEnd),
                segment(MessageSegment::MessageItem),
                exchange,
            ],
        ))
    }

    pub(super) fn generate_segment_methods(
        &self,
        segment: MessageSegment,
        shape: &TypeShape<'_>,
    ) -> [ClassElement<'a>; 2] {
        let ts = self.ts;
        let types = self.codec.types();

        self.codec.reset_locals();

        let write = self.codec.write_value(shape, VALUE);

        self.codec.reset_locals();

        let mut read = self.codec.read_value(shape, VALUE);

        read.push(ts.create_return(Some(ts.create_id(VALUE))));

        let name = segment.to_pascal();

        [
            ts.create_method(
                SPAN,
                &format!("write{name}"),
                vec![
                    BinaryMemberBuilder::create_writer_parameter(ts),
                    Parameter::new(VALUE, types.map_type(shape)),
                ],
                ts.create_void_type(),
                write,
                ModifierContainer::STATIC,
            ),
            ts.create_method(
                SPAN,
                &format!("read{name}"),
                vec![BinaryMemberBuilder::create_reader_parameter(ts)],
                types.map_type(shape),
                read,
                ModifierContainer::STATIC,
            ),
        ]
    }
}
