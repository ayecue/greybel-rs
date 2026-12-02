use typecast_binary_layout::{FieldValue, FieldsPlan, PayloadPlan, TypeContent, TypePlan};
use typedef_schema::{NumberKind, TypeShape};

use crate::code::GreyScriptCode;
use crate::codec::{GreyScriptCodec, UnsupportedItem};

/// How an encoder reaches a value: a parameter, or for a struct a prefix of its fields' parameters; or an expression,
/// for a struct one evaluating to the list of its fields.
#[derive(Clone)]
enum Access {
    Parameter(String),
    Expression(String),
}

/// Where an encoder appends the characters it writes: the encoded text `_t`, or a list joined later.
#[derive(Clone, Copy)]
enum Sink<'s> {
    Text,
    Parts(&'s str),
}

/// A value encoded as one expression: the range checks that select it and the characters it concatenates.
#[derive(Default)]
struct Concatenation {
    conditions: Vec<String>,
    pieces: Vec<String>,
}

impl Access {
    fn to_expression(&self) -> String {
        match self {
            Self::Parameter(name) => name.clone(),
            Self::Expression(expression) => expression.clone(),
        }
    }

    fn select(&self, name: &str, position: usize) -> Self {
        match self {
            Self::Parameter(prefix) => Self::Parameter(format!("{prefix}_{name}")),
            Self::Expression(list) => Self::Expression(format!("{list}[{position}]")),
        }
    }
}

impl Sink<'_> {
    fn append(self, expression: &str) -> String {
        match self {
            Self::Text => format!("_t = _t + {expression}"),
            Self::Parts(parts) => format!("{parts}.push({expression})"),
        }
    }
}

impl<'a> GreyScriptCodec<'a> {
    /// `<UNION>_VARIANTS`, variant name to index, and `encode_<variant>` for each variant.
    pub(crate) fn write_encoders(
        &self,
        code: &mut GreyScriptCode,
        plan: &'a TypePlan<'a>,
    ) -> Result<(), UnsupportedItem> {
        let TypeContent::Union(variants) = &plan.content else {
            unreachable!("find_union returns unions");
        };
        let mut entries = Vec::new();

        for variant in variants {
            entries.push(format!(
                "\"{}\": {}",
                Self::to_snake(&variant.variant.name)?,
                variant.index
            ));
        }

        code.write_line(&format!(
            "{}.{}_VARIANTS = {{{}}}",
            Self::MODULE,
            Self::to_constant(&plan.declaration.name),
            entries.join(", ")
        ));

        for variant in variants {
            let name = Self::to_snake(&variant.variant.name)?;
            let mut parameters = Vec::new();

            match &variant.payload {
                PayloadPlan::Unit => {}
                PayloadPlan::Value(shape) => {
                    self.collect_parameters(shape, "value".to_owned(), &mut parameters)?;
                }
                PayloadPlan::Fields(fields) => {
                    for field in fields.fields() {
                        self.collect_parameters(
                            &field.ty,
                            Self::to_snake(&field.field.name)?,
                            &mut parameters,
                        )?;
                    }
                }
            }

            code.write_line("");
            code.write_comment(variant.variant.docs.lines());
            code.write_block(
                &format!(
                    "{}.encode_{name} = function({})",
                    Self::MODULE,
                    parameters.join(", ")
                ),
                "end function",
                |code| {
                    let tag = if variant.index < 16384 {
                        format!("_U[{}]", variant.index)
                    } else {
                        format!("{}.uint({})", Self::MODULE, variant.index)
                    };
                    let mut body = GreyScriptCode::default();

                    match &variant.payload {
                        PayloadPlan::Unit => {
                            code.write_line(&format!(
                                "return {}",
                                tag.replace("_U[", &format!("{}.U[", Self::MODULE))
                            ));

                            return Ok(());
                        }
                        PayloadPlan::Value(shape) => self.write_value(
                            &mut body,
                            shape,
                            &Access::Parameter("value".to_owned()),
                            Sink::Text,
                            0,
                        )?,
                        PayloadPlan::Fields(fields) => self.write_fields(
                            &mut body,
                            fields,
                            &Access::Parameter(String::new()),
                            Sink::Text,
                            0,
                        )?,
                    }

                    let mut concatenation = Concatenation {
                        pieces: vec![tag.clone()],
                        ..Concatenation::default()
                    };
                    let is_concatenable = match &variant.payload {
                        PayloadPlan::Unit => unreachable!("returned above"),
                        PayloadPlan::Value(shape) => self.collect_concatenation(
                            shape,
                            &Access::Parameter("value".to_owned()),
                            &mut concatenation,
                        )?,
                        PayloadPlan::Fields(fields) => self.collect_field_concatenation(
                            fields,
                            &Access::Parameter(String::new()),
                            &mut concatenation,
                        )?,
                    };
                    let body = format!("{tag}\n{}", body.into_text());
                    let expression = concatenation.pieces.join(" + ");

                    for table in ["U", "Z"] {
                        if body.contains(&format!("_{table}["))
                            || expression.contains(&format!("_{table}["))
                        {
                            code.write_line(&format!("_{table} = {}.{table}", Self::MODULE));
                        }
                    }

                    if is_concatenable && concatenation.conditions.is_empty() {
                        code.write_line(&format!("return {expression}"));

                        return Ok(());
                    }

                    if is_concatenable {
                        code.write_line(&format!(
                            "if {} then return {expression}",
                            concatenation.conditions.join(" and ")
                        ));
                    }

                    code.write_line(&format!("_t = {tag}"));

                    for line in body.lines().skip(1) {
                        code.write_line(line);
                    }

                    code.write_line("return _t");

                    Ok::<_, UnsupportedItem>(())
                },
            )?;
        }

        Ok(())
    }

    fn collect_parameters(
        &self,
        shape: &TypeShape<'a>,
        name: String,
        parameters: &mut Vec<String>,
    ) -> Result<(), UnsupportedItem> {
        if let TypeShape::Struct(struct_name) = shape {
            let TypeContent::Struct(fields) = &self.find_plan(struct_name).content else {
                unreachable!("a struct shape names a struct");
            };

            for field in fields.fields() {
                self.collect_parameters(
                    &field.ty,
                    format!("{name}_{}", Self::to_snake(&field.field.name)?),
                    parameters,
                )?;
            }

            return Ok(());
        }

        parameters.push(name);

        Ok(())
    }

    fn write_fields(
        &self,
        code: &mut GreyScriptCode,
        fields: &FieldsPlan<'a>,
        access: &Access,
        sink: Sink<'_>,
        depth: usize,
    ) -> Result<(), UnsupportedItem> {
        let positions: Vec<_> = fields
            .fields()
            .map(|field| field.field.name.as_str())
            .collect();
        let select = |name: &str| -> Result<Access, UnsupportedItem> {
            let position = positions
                .iter()
                .position(|field| *field == name)
                .expect("a field of the plan");
            let snake = Self::to_snake(name)?;

            Ok(match access {
                Access::Parameter(prefix) if prefix.is_empty() => Access::Parameter(snake),
                _ => access.select(&snake, position),
            })
        };

        for block in &fields.blocks {
            for unit in 0..block.flags.len() {
                code.write_line(&format!("_flags{depth}_{unit} = 0"));
            }

            for field in &block.fields {
                if !field.presence.is_required() {
                    return Err(UnsupportedItem(format!(
                        "the optional field `{}`",
                        field.field.name
                    )));
                }

                if let FieldValue::Flag(bit) = field.value {
                    code.write_line(&format!(
                        "if {} then _flags{depth}_{} = _flags{depth}_{} + {}",
                        select(&field.field.name)?.to_expression(),
                        bit.unit,
                        bit.unit,
                        bit.mask
                    ));
                }
            }

            for (unit, mask) in block.flags.iter().enumerate() {
                let character = if u32::from(*mask) < Self::SINGLE_UNIT_VALUES {
                    format!("_U[_flags{depth}_{unit}]")
                } else {
                    format!("char({} + _flags{depth}_{unit})", Self::FIRST_CHARACTER)
                };

                code.write_line(&sink.append(&character));
            }

            for field in &block.fields {
                match &field.value {
                    FieldValue::Flag(_) => {}
                    FieldValue::Value(shape) => {
                        self.write_value(code, shape, &select(&field.field.name)?, sink, depth)?;
                    }
                    FieldValue::Flatten { name, .. } => {
                        return Err(UnsupportedItem(format!("the flattened field of `{name}`")));
                    }
                }
            }
        }

        Ok(())
    }

    fn write_value(
        &self,
        code: &mut GreyScriptCode,
        shape: &TypeShape<'a>,
        access: &Access,
        sink: Sink<'_>,
        depth: usize,
    ) -> Result<(), UnsupportedItem> {
        let value = access.to_expression();

        match shape {
            TypeShape::Bool | TypeShape::Number(NumberKind::U8, _) => {
                code.write_line(&sink.append(&format!("_U[{value}]")));
            }
            TypeShape::Number(NumberKind::I8, _) => {
                code.write_line(&sink.append(&format!("_U[({value} + 256) % 256]")));
            }
            TypeShape::Number(kind, _) => {
                let value = if matches!(access, Access::Expression(expression) if expression.contains('['))
                {
                    code.write_line(&format!("_number{depth} = {value}"));

                    format!("_number{depth}")
                } else {
                    value
                };
                let line = if Self::is_signed(*kind)? {
                    format!(
                        "if {value} >= -8192 and {value} < 8192 then {} else {}",
                        sink.append(&format!("_Z[{value}]")),
                        sink.append(&format!("{}.int({value})", Self::MODULE))
                    )
                } else {
                    format!(
                        "if {value} < 16384 then {} else {}",
                        sink.append(&format!("_U[{value}]")),
                        sink.append(&format!("{}.uint({value})", Self::MODULE))
                    )
                };

                code.write_line(&line);
            }
            TypeShape::String(_) => {
                code.write_line(&sink.append(&format!("{}.text({value})", Self::MODULE)));
            }
            TypeShape::Enumeration(name) => {
                code.write_line(&sink.append(&format!(
                    "_U[{}.{}_MEMBERS[{value}]]",
                    Self::MODULE,
                    Self::to_constant(name)
                )));
            }
            TypeShape::Struct(name) => {
                let TypeContent::Struct(fields) = &self.find_plan(name).content else {
                    unreachable!("a struct shape names a struct");
                };

                self.write_fields(code, fields, access, sink, depth)?;
            }
            TypeShape::List(item, _) => {
                let parts = format!("_parts{depth}");
                let item_name = format!("_item{depth}");

                code.write_line(&sink.append(&format!("{}.uint({value}.len)", Self::MODULE)));

                if matches!(**item, TypeShape::Number(..) | TypeShape::Bool) {
                    code.write_line(&format!(
                        "if typeof({value}) == \"string\" then {}",
                        sink.append(&value)
                    ));
                    code.write_line(&format!("if typeof({value}) != \"string\" then"));
                } else {
                    code.write_line(&format!(
                        "if {value}.len > 0 and typeof({value}[0]) == \"string\" then {}",
                        sink.append(&format!("{value}.join(\"\")"))
                    ));
                    code.write_line(&format!(
                        "if {value}.len == 0 or typeof({value}[0]) != \"string\" then"
                    ));
                }

                code.write_inner_lines(|code| {
                    code.write_line(&format!("{parts} = []"));
                    code.write_block(&format!("for {item_name} in {value}"), "end for", |code| {
                        let item_access = Access::Expression(item_name.clone());
                        let mut concatenation = Concatenation::default();

                        if !self.collect_concatenation(item, &item_access, &mut concatenation)? {
                            return self.write_value(
                                code,
                                item,
                                &item_access,
                                Sink::Parts(&parts),
                                depth + 1,
                            );
                        }

                        let push = Sink::Parts(&parts).append(&concatenation.pieces.join(" + "));

                        if concatenation.conditions.is_empty() {
                            code.write_line(&push);

                            return Ok(());
                        }

                        code.write_line(&format!(
                            "if {} then",
                            concatenation.conditions.join(" and ")
                        ));
                        code.write_inner_lines(|code| code.write_line(&push));
                        code.write_line("else");
                        code.write_inner_lines(|code| {
                            self.write_value(
                                code,
                                item,
                                &item_access,
                                Sink::Parts(&parts),
                                depth + 1,
                            )
                        })?;
                        code.write_line("end if");

                        Ok(())
                    })?;
                    code.write_line(&sink.append(&format!("{parts}.join(\"\")")));

                    Ok::<_, UnsupportedItem>(())
                })?;
                code.write_line("end if");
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

    /// Whether every field of `fields` encodes as part of one expression, collecting it into `concatenation`.
    fn collect_field_concatenation(
        &self,
        fields: &FieldsPlan<'a>,
        access: &Access,
        concatenation: &mut Concatenation,
    ) -> Result<bool, UnsupportedItem> {
        let positions: Vec<_> = fields
            .fields()
            .map(|field| field.field.name.as_str())
            .collect();

        for block in &fields.blocks {
            if !block.flags.is_empty() {
                return Ok(false);
            }

            for field in &block.fields {
                let FieldValue::Value(shape) = &field.value else {
                    return Ok(false);
                };

                if !field.presence.is_required() {
                    return Ok(false);
                }

                let snake = Self::to_snake(&field.field.name)?;
                let position = positions
                    .iter()
                    .position(|name| *name == field.field.name)
                    .expect("a field of the plan");
                let field_access = match access {
                    Access::Parameter(prefix) if prefix.is_empty() => Access::Parameter(snake),
                    _ => access.select(&snake, position),
                };

                if !self.collect_concatenation(shape, &field_access, concatenation)? {
                    return Ok(false);
                }
            }
        }

        Ok(true)
    }

    /// Whether `shape` encodes as part of one expression, collecting its range checks and characters.
    fn collect_concatenation(
        &self,
        shape: &TypeShape<'a>,
        access: &Access,
        concatenation: &mut Concatenation,
    ) -> Result<bool, UnsupportedItem> {
        let value = access.to_expression();

        match shape {
            TypeShape::Bool | TypeShape::Number(NumberKind::U8, _) => {
                concatenation.pieces.push(format!("_U[{value}]"));
            }
            TypeShape::Number(NumberKind::I8, _) => {
                concatenation
                    .pieces
                    .push(format!("_U[({value} + 256) % 256]"));
            }
            TypeShape::Number(kind, _) => {
                if Self::is_signed(*kind)? {
                    concatenation
                        .conditions
                        .push(format!("{value} >= -8192 and {value} < 8192"));
                    concatenation.pieces.push(format!("_Z[{value}]"));
                } else {
                    concatenation.conditions.push(format!("{value} < 16384"));
                    concatenation.pieces.push(format!("_U[{value}]"));
                }
            }
            TypeShape::String(_) => {
                concatenation
                    .pieces
                    .push(format!("{}.text({value})", Self::MODULE));
            }
            TypeShape::Enumeration(name) => {
                concatenation.pieces.push(format!(
                    "_U[{}.{}_MEMBERS[{value}]]",
                    Self::MODULE,
                    Self::to_constant(name)
                ));
            }
            TypeShape::Struct(name) => {
                let TypeContent::Struct(fields) = &self.find_plan(name).content else {
                    unreachable!("a struct shape names a struct");
                };

                return self.collect_field_concatenation(fields, access, concatenation);
            }
            _ => return Ok(false),
        }

        Ok(true)
    }
}
