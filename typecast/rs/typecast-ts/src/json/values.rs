use oxc_ast::ast::Expression;
use typedef_schema::{Import, NumberKind, TypeShape};

use super::JsonCodec;

const JSON_VALUE: &str = "JsonValue";

impl<'a> JsonCodec<'_, 'a> {
    /// The `JsonValue` codec of values of `shape`, checking their requirements when the reader validates.
    pub(super) fn map_codec(&self, shape: &TypeShape<'_>) -> Expression<'a> {
        let ts = self.ts;
        let value = |name: &str| ts.create_member(ts.create_id(JSON_VALUE), name);
        let call = |name: &str, arguments: Vec<Expression<'a>>| {
            ts.create_method_call(ts.create_id(JSON_VALUE), name, arguments)
        };
        let with_length = |codec: Expression<'a>, arguments: Vec<Expression<'a>>| {
            call(
                "createLengthCheck",
                [codec].into_iter().chain(arguments).collect(),
            )
        };

        match shape {
            TypeShape::Bool => value("bool"),
            TypeShape::Char => value("char"),
            TypeShape::String(requirements) if requirements.is_any() => value("string"),
            TypeShape::String(requirements) => with_length(
                value("string"),
                self.requirements.create_string_arguments(requirements),
            ),
            TypeShape::Bytes(length) if length.is_any() => value("bytes"),
            TypeShape::Bytes(length) => with_length(
                value("bytes"),
                self.requirements.create_length_arguments(*length),
            ),
            TypeShape::Number(kind, _) => {
                let codec = value(Self::create_number_codec(*kind));

                match self.requirements.create_bound_arguments(shape) {
                    Some(bounds) => call(
                        "createRangeCheck",
                        [codec].into_iter().chain(bounds).collect(),
                    ),
                    None => codec,
                }
            }
            TypeShape::List(item, length) => {
                let codec = call("createList", vec![self.map_codec(item)]);

                if length.is_any() {
                    codec
                } else {
                    with_length(codec, self.requirements.create_length_arguments(*length))
                }
            }
            TypeShape::Record {
                key,
                value: entry,
                length,
            } => {
                let builder = match **key {
                    TypeShape::Enumeration(_) => "createMap",
                    _ => "createRecord",
                };
                let codec = call(builder, vec![self.map_codec(key), self.map_codec(entry)]);

                if length.is_any() {
                    codec
                } else {
                    with_length(codec, self.requirements.create_length_arguments(*length))
                }
            }
            TypeShape::Nullable(inner) => call("createNullable", vec![self.map_codec(inner)]),
            TypeShape::Struct(name) | TypeShape::Union(name) => call(
                "createDeclared",
                vec![ts.create_thunk(ts.create_path(name))],
            ),
            TypeShape::Enumeration(name) => call(
                "createEnumeration",
                vec![
                    ts.create_string_literal(Import::strip_alias(name)),
                    ts.create_thunk(ts.create_path(name)),
                ],
            ),
        }
    }

    fn create_number_codec(kind: NumberKind) -> &'static str {
        match kind {
            NumberKind::U8 => "u8",
            NumberKind::U16 => "u16",
            NumberKind::U32 | NumberKind::Fixed32 => "u32",
            NumberKind::U64 | NumberKind::Fixed64 => "u64",
            NumberKind::I8 => "i8",
            NumberKind::I16 => "i16",
            NumberKind::I32 => "i32",
            NumberKind::I64 => "i64",
            NumberKind::F32 => "f32",
            NumberKind::F64 => "f64",
        }
    }
}
