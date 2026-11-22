use typedef_cs::{CsNumber, CsText, CsType};
use typedef_schema::{NumberKind, TypeShape};

use super::JsonCodec;
use crate::requirements::CsRequirementBuilder;

const JSON_VALUE: &str = "global::Typecast.Json.Values.JsonValue";

impl JsonCodec<'_> {
    /// The `JsonValue` codec of values of `shape`, checking their requirements when the reader validates.
    pub(super) fn map_codec(&self, shape: &TypeShape<'_>) -> String {
        match shape {
            TypeShape::Bool => format!("{JSON_VALUE}.Bool"),
            TypeShape::Char => format!("{JSON_VALUE}.Char"),
            TypeShape::String(requirements) if requirements.is_any() => {
                format!("{JSON_VALUE}.String")
            }
            TypeShape::String(requirements) => Self::with_length(
                &format!("{JSON_VALUE}.String"),
                &self.requirements.create_string_arguments(requirements),
            ),
            TypeShape::Bytes(length) if length.is_any() => format!("{JSON_VALUE}.Bytes"),
            TypeShape::Bytes(length) => Self::with_length(
                &format!("{JSON_VALUE}.Bytes"),
                &CsRequirementBuilder::create_length_arguments(*length),
            ),
            TypeShape::Number(kind, _) => {
                let codec = format!("{JSON_VALUE}.{}", Self::create_number_codec(*kind));

                match CsRequirementBuilder::resolve_bounds(*kind, shape) {
                    Some((min, max)) => {
                        let ty = kind.to_cs_type();

                        format!(
                            "{JSON_VALUE}.CreateRangeCheck({codec}, ({ty})({min}), ({ty})({max}))"
                        )
                    }
                    None => codec,
                }
            }
            TypeShape::List(item, length) => {
                let codec = format!("{JSON_VALUE}.CreateList({})", self.map_codec(item));

                if length.is_any() {
                    codec
                } else {
                    Self::with_length(
                        &codec,
                        &CsRequirementBuilder::create_length_arguments(*length),
                    )
                }
            }
            TypeShape::Record { key, value, length } => {
                let codec = format!(
                    "{JSON_VALUE}.CreateRecord({}, {})",
                    self.map_key_codec(key),
                    self.map_codec(value)
                );

                if length.is_any() {
                    codec
                } else {
                    Self::with_length(
                        &codec,
                        &CsRequirementBuilder::create_length_arguments(*length),
                    )
                }
            }
            TypeShape::Nullable(inner) if inner.is_value_type() => {
                format!(
                    "{JSON_VALUE}.CreateNullableValue({})",
                    self.map_codec(inner)
                )
            }
            TypeShape::Nullable(inner) => {
                format!(
                    "{JSON_VALUE}.CreateNullableReference({})",
                    self.map_codec(inner)
                )
            }
            TypeShape::Struct(name) | TypeShape::Union(name) => {
                let name = name.to_pascal_name();

                format!(
                    "new global::Typecast.Json.Values.JsonCodec<{name}>((output, item) => item.WriteJson(output), {name}.ReadJson)"
                )
            }
            TypeShape::Enumeration(name) => format!("{}.Json", name.to_enumeration_class_name()),
        }
    }

    /// The codec of record keys of `shape`: strings, checked against their requirements, or enumeration members.
    fn map_key_codec(&self, shape: &TypeShape<'_>) -> String {
        match shape {
            TypeShape::String(requirements) if requirements.is_any() => {
                format!("{JSON_VALUE}.StringKey")
            }
            TypeShape::String(requirements) => format!(
                "new global::Typecast.Json.Values.JsonStringKey({})",
                self.requirements.create_string_arguments(requirements)
            ),
            TypeShape::Enumeration(name) => format!("{}.Json", name.to_enumeration_class_name()),
            _ => unreachable!("record keys are strings or enumerations"),
        }
    }

    fn with_length(codec: &str, arguments: &str) -> String {
        format!("{JSON_VALUE}.CreateLengthCheck({codec}, {arguments})")
    }

    fn create_number_codec(kind: NumberKind) -> &'static str {
        match kind {
            NumberKind::U8 => "U8",
            NumberKind::U16 => "U16",
            NumberKind::U32 | NumberKind::Fixed32 => "U32",
            NumberKind::U64 | NumberKind::Fixed64 => "U64",
            NumberKind::I8 => "I8",
            NumberKind::I16 => "I16",
            NumberKind::I32 => "I32",
            NumberKind::I64 => "I64",
            NumberKind::F32 => "F32",
            NumberKind::F64 => "F64",
        }
    }
}
