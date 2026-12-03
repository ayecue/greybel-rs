use std::collections::BTreeSet;

use typecast_termbase_layout::{FieldsPlan, TypeContent, TypePlan};
use typedef_schema::TypeShape;

use crate::code::GreyScriptCode;
use crate::codec::{GreyScriptCodec, UnsupportedItem};

/// Where a decoded value goes.
enum Target<'t> {
    Key { owner: &'t str, key: &'t str },
    Push(&'t str),
}

impl Target<'_> {
    fn assign(&self, expression: &str) -> String {
        match self {
            Self::Key { owner, key } => format!("{owner}.{key} = {expression}"),
            Self::Push(list) => format!("{list}.push({expression})"),
        }
    }
}

impl<'a> GreyScriptCodec<'a> {
    /// `decode_<union>` reads a line's body, the header, the numbers and the strings separated by `|`, into the list
    /// of the header's count of values; every line of the format is a batch, so a single value is a list of one. It
    /// returns null when the body isn't such a line. It calls the variant's `decode_<variant>` through `read_<union>`
    /// and the table `<UNION>_DECODERS`. In those, `_values` is the texts of the numbers and `_i` the next one; `_texts`
    /// is the strings and `_position` their next character; `_cursor` is `[_i, _position]` before and after the
    /// variant's fields. `decoder_declarations` names the structs and enumerations of the decoded unions; each struct
    /// and variant gets a `type` declaration.
    pub(crate) fn write_decoder(
        &self,
        code: &mut GreyScriptCode,
        plan: &'a TypePlan<'a>,
        decoder_declarations: &BTreeSet<String>,
    ) -> Result<(), UnsupportedItem> {
        let TypeContent::Union(variants) = &plan.content else {
            unreachable!("find_union returns unions");
        };
        let union_name = plan.name();
        let name = Self::to_snake(union_name)?;
        let table = format!("{}_DECODERS", Self::to_constant(union_name));
        let mut variant_types = Vec::new();
        let mut entries = Vec::new();

        for struct_plan in self.layout.types() {
            if let TypeContent::Struct(fields) = &struct_plan.content
                && decoder_declarations.contains(struct_plan.name())
            {
                code.write_comment(struct_plan.declaration.docs.lines());
                Self::write_type(code, struct_plan.name(), None, fields)?;
                code.write_line("");
            }
        }

        for variant in variants {
            let snake = Self::to_snake(&variant.variant.name)?;
            let type_name = format!("{}{union_name}", variant.variant.name);

            code.write_comment(variant.variant.docs.lines());
            Self::write_type(code, &type_name, Some(&snake), &variant.fields)?;
            code.write_line("");
            code.write_block(
                &format!(
                    "decode_{snake} = function(_values: list<string>, _texts: string, _cursor: list<number>): {type_name}|null"
                ),
                "end function",
                |code| {
                    code.write_line(&format!("_value = {{\"kind\": \"{snake}\"}}"));
                    code.write_line("_i = _cursor[0]");
                    code.write_line("_position = _cursor[1]");
                    self.write_fields_read(code, &variant.fields, "_value", 0)?;
                    code.write_line("_cursor[0] = _i");
                    code.write_line("_cursor[1] = _position");
                    code.write_line("return _value");

                    Ok::<_, UnsupportedItem>(())
                },
            )?;
            code.write_line("");
            entries.push(format!("{}: @decode_{snake}", variant.index));
            variant_types.push(type_name);
        }

        code.write_comment(plan.declaration.docs.lines());

        if variant_types.is_empty() {
            code.write_line(&format!("type {union_name} = null"));
        } else {
            code.write_line(&format!("type {union_name} = {}", variant_types.join("|")));
        }

        code.write_line(&format!("{table} = {{{}}}", entries.join(", ")));
        code.write_line("");
        code.write_line(&format!(
            "// The `{union_name}` at `_cursor`: its variant index, then the variant's fields."
        ));
        code.write_block(
            &format!(
                "read_{name} = function(_values: list<string>, _texts: string, _cursor: list<number>): {union_name}|null"
            ),
            "end function",
            |code| {
                code.write_line("if _cursor[0] >= _values.len then return null");
                code.write_line("_variant = val(_values[_cursor[0]])");
                code.write_line(&format!("if not {table}.hasIndex(_variant) then return null"));
                code.write_line("_cursor[0] = _cursor[0] + 1");
                code.write_line(&format!("_decode = @{table}[_variant]"));
                code.write_line("return _decode(_values, _texts, _cursor)");
            },
        );
        code.write_line("");
        code.write_line(&format!(
            "// The `{union_name}` values of a line, in order, from the text between its prefix and its end: exactly the"
        ));
        code.write_line(
            "// header's count of them, an empty list for count 0; null when the text isn't such a line.",
        );
        code.write_block(
            &format!("export decode_{name} = function(text: string): list<{union_name}>|null"),
            "end function",
            |code| {
                Self::write_body_split(code);
                code.write_line(
                    "if _header.len != 3 or val(_header[0]) > MINOR or _header[1] != \"0\" then return null",
                );
                code.write_line("_count = val(_header[2])");
                code.write_block("if _count == 0 then", "end if", |code| {
                    code.write_line("if _texts == \"\" and _values == [\"\"] then return []");
                    code.write_line("return null");
                });
                code.write_line("_cursor = [0, 0]");
                code.write_line("_batch = []");
                code.write_block("while _batch.len < _count", "end while", |code| {
                    code.write_line(&format!("_value = read_{name}(_values, _texts, _cursor)"));
                    code.write_line("if _value == null then return null");
                    code.write_line("_batch.push(_value)");
                });
                code.write_line(
                    "if _cursor[0] != _values.len or _cursor[1] != _texts.len then return null",
                );
                code.write_line("return _batch");
            },
        );

        Ok(())
    }

    /// Splits `text` at its first two `|` into `_header`, the header's numbers, `_values`, the texts of the numbers,
    /// and `_texts`, the strings.
    fn write_body_split(code: &mut GreyScriptCode) {
        code.write_line("_end = text.indexOf(\"|\")");
        code.write_line("if _end == null then return null");
        code.write_line("_header = text[:_end].split(\",\")");
        code.write_line("_texts = text[_end + 1:]");
        code.write_line("_end = _texts.indexOf(\"|\")");
        code.write_line("if _end == null then return null");
        code.write_line("_values = _texts[:_end].split(\",\")");
        code.write_line("_texts = _texts[_end + 1:]");
    }

    /// A `type` with a member per field, after `kind`, the variant's name, when there is one.
    fn write_type(
        code: &mut GreyScriptCode,
        name: &str,
        kind: Option<&str>,
        fields: &FieldsPlan<'a>,
    ) -> Result<(), UnsupportedItem> {
        code.write_block(&format!("type {name}"), "end type", |code| {
            if let Some(kind) = kind {
                code.write_line(&format!("kind: \"{kind}\""));
            }

            for field in fields.fields() {
                code.write_comment(field.field.docs.lines());
                code.write_line(&format!(
                    "{}: {}",
                    Self::to_snake(&field.field.name)?,
                    Self::write_value_type(&field.ty)?
                ));
            }

            Ok(())
        })
    }

    fn write_value_type(shape: &TypeShape<'a>) -> Result<String, UnsupportedItem> {
        match shape {
            TypeShape::Bool | TypeShape::Number(..) => Ok("number".to_owned()),
            TypeShape::String(_) => Ok("string".to_owned()),
            TypeShape::Enumeration(name) | TypeShape::Struct(name) => Ok((*name).to_owned()),
            TypeShape::List(item, _) => Ok(format!("list<{}>", Self::write_value_type(item)?)),
            shape => Err(UnsupportedItem(format!("decoding the shape {shape:?}"))),
        }
    }

    /// Reads `fields` into `owner`, first checking the numbers they have before any list's items are there, and again
    /// after each list for the fields after it.
    fn write_fields_read(
        &self,
        code: &mut GreyScriptCode,
        fields: &FieldsPlan<'a>,
        owner: &str,
        depth: usize,
    ) -> Result<(), UnsupportedItem> {
        if fields.fields().any(|field| field.is_unit_list) {
            return Err(UnsupportedItem("decoding unit lists".to_owned()));
        }

        let fields: Vec<_> = fields.fields().collect();
        let mut offset = 0;
        let mut is_checked = false;

        for (position, field) in fields.iter().enumerate() {
            if !is_checked {
                let count: usize = fields[position..]
                    .iter()
                    .map(|field| self.count_values(&field.ty))
                    .sum();

                code.write_line(&format!(
                    "if _i + {} > _values.len then return null",
                    offset + count
                ));
                is_checked = true;
            }

            let key = Self::to_snake(&field.field.name)?;

            self.write_value_read(
                code,
                &field.ty,
                &Target::Key { owner, key: &key },
                depth,
                &mut offset,
            )?;

            if self.has_items(&field.ty) {
                is_checked = false;
            }
        }

        Self::write_offset(code, &mut offset);

        Ok(())
    }

    /// Moves `_i` past the numbers read at offsets from it.
    fn write_offset(code: &mut GreyScriptCode, offset: &mut usize) {
        if *offset > 0 {
            code.write_line(&format!("_i = _i + {offset}"));
            *offset = 0;
        }
    }

    /// The count of numbers a value of `shape` has before any list's items.
    fn count_values(&self, shape: &TypeShape<'a>) -> usize {
        match shape {
            TypeShape::Struct(name) => self
                .find_struct_fields(name)
                .fields()
                .map(|field| self.count_values(&field.ty))
                .sum(),
            _ => 1,
        }
    }

    /// Whether a value of `shape` has a list, whose items come after its count.
    fn has_items(&self, shape: &TypeShape<'a>) -> bool {
        match shape {
            TypeShape::List(..) => true,
            TypeShape::Struct(name) => self
                .find_struct_fields(name)
                .fields()
                .any(|field| self.has_items(&field.ty)),
            _ => false,
        }
    }

    /// Reads the value of `shape`, whose numbers before any list's items were checked, at `offset` from `_i`.
    fn write_value_read(
        &self,
        code: &mut GreyScriptCode,
        shape: &TypeShape<'a>,
        target: &Target<'_>,
        depth: usize,
        offset: &mut usize,
    ) -> Result<(), UnsupportedItem> {
        let number = if *offset == 0 {
            "_values[_i]".to_owned()
        } else {
            format!("_values[_i + {offset}]")
        };

        match shape {
            TypeShape::Bool => code.write_line(&target.assign(&format!("val({number}) == 1"))),
            TypeShape::Number(..) => code.write_line(&target.assign(&format!("val({number})"))),
            TypeShape::Enumeration(name) => {
                code.write_line(&format!("_member = val({number})"));
                code.write_line(&format!(
                    "if not {}_NAMES.hasIndex(_member) then return null",
                    Self::to_constant(name)
                ));
                code.write_line(&target.assign("_member"));
            }
            TypeShape::String(_) => {
                code.write_line(&format!("_length = val({number})"));
                code.write_line(
                    "if _length < 0 or _position + _length > _texts.len then return null",
                );
                code.write_line(&target.assign("_texts[_position : _position + _length]"));
                code.write_line("_position = _position + _length");
            }
            TypeShape::Struct(name) if self.has_items(shape) => {
                let owner = format!("_value{depth}");

                Self::write_offset(code, offset);
                code.write_line(&format!("{owner} = {{}}"));
                self.write_fields_read(code, self.find_struct_fields(name), &owner, depth + 1)?;
                code.write_line(&target.assign(&owner));

                return Ok(());
            }
            TypeShape::Struct(name) => {
                let owner = format!("_value{depth}");

                code.write_line(&format!("{owner} = {{}}"));

                for field in self.find_struct_fields(name).fields() {
                    let key = Self::to_snake(&field.field.name)?;

                    self.write_value_read(
                        code,
                        &field.ty,
                        &Target::Key {
                            owner: &owner,
                            key: &key,
                        },
                        depth + 1,
                        offset,
                    )?;
                }

                code.write_line(&target.assign(&owner));

                return Ok(());
            }
            TypeShape::List(item, _) => {
                let count = format!("_count{depth}");
                let items = format!("_items{depth}");

                code.write_line(&format!("{count} = val({number})"));
                *offset += 1;
                Self::write_offset(code, offset);

                if matches!(**item, TypeShape::Number(..)) {
                    code.write_line(&format!(
                        "if {count} < 0 or _i + {count} > _values.len then return null"
                    ));
                    code.write_line(&format!("{items} = _values[_i : _i + {count}]"));
                    code.write_block(
                        &format!("for _index in {items}.indexes"),
                        "end for",
                        |code| {
                            code.write_line(&format!("{items}[_index] = val({items}[_index])"));
                        },
                    );
                    code.write_line(&format!("_i = _i + {count}"));
                    code.write_line(&target.assign(&items));

                    return Ok(());
                }

                let width = self.count_values(item);

                code.write_line(&format!(
                    "if {count} < 0 or _i + {count} * {width} > _values.len then return null"
                ));
                code.write_line(&format!("{items} = []"));
                code.write_block(
                    &format!("while {items}.len < {count}"),
                    "end while",
                    |code| {
                        if let TypeShape::Struct(name) = &**item
                            && self.has_items(item)
                        {
                            let owner = format!("_value{}", depth + 1);

                            code.write_line(&format!("{owner} = {{}}"));
                            self.write_fields_read(
                                code,
                                self.find_struct_fields(name),
                                &owner,
                                depth + 2,
                            )?;
                            code.write_line(&format!("{items}.push({owner})"));

                            return Ok(());
                        }

                        let mut item_offset = 0;

                        self.write_value_read(
                            code,
                            item,
                            &Target::Push(&items),
                            depth + 1,
                            &mut item_offset,
                        )?;
                        Self::write_offset(code, &mut item_offset);

                        Ok::<_, UnsupportedItem>(())
                    },
                )?;
                code.write_line(&target.assign(&items));

                return Ok(());
            }
            shape => {
                return Err(UnsupportedItem(format!("decoding the shape {shape:?}")));
            }
        }

        *offset += 1;

        Ok(())
    }
}
