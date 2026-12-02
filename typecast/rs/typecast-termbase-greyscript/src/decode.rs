use typecast_binary_layout::{FieldValue, FieldsPlan, PayloadPlan, TypeContent, TypePlan};
use typedef_schema::{NumberKind, TypeShape};

use crate::code::GreyScriptCode;
use crate::codec::{GreyScriptCodec, UnsupportedItem};

/// Where a decoder puts a value it reads: a key of a map, or the end of a list.
enum Target<'t> {
    Key { map: &'t str, key: &'t str },
    Push(&'t str),
}

impl Target<'_> {
    fn assign(&self, expression: &str) -> String {
        match self {
            Self::Key { map, key } => format!("{map}.{key} = {expression}"),
            Self::Push(list) => format!("{list}.push({expression})"),
        }
    }
}

impl<'a> GreyScriptCodec<'a> {
    /// `decode_<union>(text)`: a map with `kind`, the variant's `snake_case` name, and its fields, or null when `text`
    /// isn't exactly one value.
    pub(crate) fn write_decoder(
        &self,
        code: &mut GreyScriptCode,
        plan: &'a TypePlan<'a>,
    ) -> Result<(), UnsupportedItem> {
        let TypeContent::Union(variants) = &plan.content else {
            unreachable!("find_union returns unions");
        };
        let name = Self::to_snake(&plan.declaration.name)?;

        code.write_comment(plan.declaration.docs.lines());

        code.write_block(
            &format!("{}.decode_{name} = function(text)", Self::MODULE),
            "end function",
            |code| {
                code.write_line(&format!("_reader = {}.reader(text)", Self::MODULE));
                code.write_line(&format!("_variant = {}.read_uint(_reader)", Self::MODULE));
                code.write_line("_value = null");

                for (position, variant) in variants.iter().enumerate() {
                    let keyword = if position == 0 { "if" } else { "else if" };

                    code.write_line(&format!("{keyword} _variant == {} then", variant.index));
                    code.write_inner_lines(|code| {
                        code.write_line(&format!(
                            "_value = {{\"kind\": \"{}\"}}",
                            Self::to_snake(&variant.variant.name)?
                        ));

                        match &variant.payload {
                            PayloadPlan::Unit => Ok(()),
                            PayloadPlan::Value(shape) => self.write_read(
                                code,
                                shape,
                                &Target::Key {
                                    map: "_value",
                                    key: "value",
                                },
                                0,
                            ),
                            PayloadPlan::Fields(fields) => {
                                self.write_field_reads(code, fields, "_value", 0)
                            }
                        }
                    })?;
                }

                if !variants.is_empty() {
                    code.write_line("end if");
                }

                code.write_line(
                    "if _value == null or not _reader.is_valid or _reader.position != text.len then return null",
                );
                code.write_line("return _value");

                Ok(())
            },
        )
    }

    fn write_field_reads(
        &self,
        code: &mut GreyScriptCode,
        fields: &FieldsPlan<'a>,
        map: &str,
        depth: usize,
    ) -> Result<(), UnsupportedItem> {
        for block in &fields.blocks {
            for unit in 0..block.flags.len() {
                code.write_line(&format!(
                    "_flags{depth}_{unit} = {}.read_unit(_reader)",
                    Self::MODULE
                ));
            }

            for field in &block.fields {
                if !field.presence.is_required() {
                    return Err(UnsupportedItem(format!(
                        "the optional field `{}`",
                        field.field.name
                    )));
                }

                let key = Self::to_snake(&field.field.name)?;
                let target = Target::Key { map, key: &key };

                match &field.value {
                    FieldValue::Flag(bit) => code.write_line(&target.assign(&format!(
                        "floor(_flags{depth}_{} / {}) % 2 == 1",
                        bit.unit, bit.mask
                    ))),
                    FieldValue::Value(shape) => self.write_read(code, shape, &target, depth)?,
                    FieldValue::Flatten { name, .. } => {
                        return Err(UnsupportedItem(format!("the flattened field of `{name}`")));
                    }
                }
            }
        }

        Ok(())
    }

    fn write_read(
        &self,
        code: &mut GreyScriptCode,
        shape: &TypeShape<'a>,
        target: &Target<'_>,
        depth: usize,
    ) -> Result<(), UnsupportedItem> {
        let module = Self::MODULE;

        match shape {
            TypeShape::Bool => {
                code.write_line(&target.assign(&format!("{module}.read_byte(_reader) == 1")));
            }
            TypeShape::Number(NumberKind::U8, _) => {
                code.write_line(&target.assign(&format!("{module}.read_byte(_reader)")));
            }
            TypeShape::Number(NumberKind::I8, _) => {
                code.write_line(
                    &target.assign(&format!("({module}.read_byte(_reader) + 128) % 256 - 128")),
                );
            }
            TypeShape::Number(kind, _) => {
                let function = if Self::is_signed(*kind)? {
                    "read_int"
                } else {
                    "read_uint"
                };

                code.write_line(&target.assign(&format!("{module}.{function}(_reader)")));
            }
            TypeShape::String(_) => {
                code.write_line(&target.assign(&format!("{module}.read_text(_reader)")));
            }
            TypeShape::Enumeration(name) => {
                let names = format!("{module}.{}_NAMES", Self::to_constant(name));
                let member = format!("_member{depth}");

                code.write_line(&format!("{member} = {module}.read_uint(_reader)"));
                code.write_line(&format!(
                    "if {names}.hasIndex({member}) then {} else _reader.is_valid = false",
                    target.assign(&format!("{names}[{member}]"))
                ));
            }
            TypeShape::Struct(name) => {
                let TypeContent::Struct(fields) = &self.find_plan(name).content else {
                    unreachable!("a struct shape names a struct");
                };
                let map = format!("_map{depth}");

                code.write_line(&format!("{map} = {{}}"));
                self.write_field_reads(code, fields, &map, depth + 1)?;
                code.write_line(&target.assign(&map));
            }
            TypeShape::List(item, _) => {
                let list = format!("_list{depth}");
                let count = format!("_count{depth}");

                code.write_line(&format!("{list} = []"));
                code.write_line(&format!("{count} = {module}.read_uint(_reader)"));
                code.write_block(
                    &format!("while {list}.len < {count} and _reader.is_valid"),
                    "end while",
                    |code| self.write_read(code, item, &Target::Push(&list), depth + 1),
                )?;
                code.write_line(&target.assign(&list));
            }
            TypeShape::Char
            | TypeShape::Bytes(_)
            | TypeShape::Record { .. }
            | TypeShape::Nullable(_)
            | TypeShape::Union(_) => {
                return Err(UnsupportedItem(format!("values of the shape {shape:?}")));
            }
        }

        Ok(())
    }
}
