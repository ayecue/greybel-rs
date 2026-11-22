mod length;
mod property;
mod range;

use std::cell::Cell;

pub use property::Property;
use typecast_binary_layout::{BinaryLayout, Bit, BlockPlan, FieldPlan, FieldValue, FieldsPlan};
use typedef_cs::{CsCode, CsNumber, CsOwner, CsText, CsType, PropertyForm};
use typedef_schema::TypeShape;

use crate::requirements::CsRequirementBuilder;

const WRITER: &str = "writer";
const READER: &str = "reader";

/// Writes the C# statements that write and read values with typecast-binary's `BinaryWriter` and `BinaryReader`.
pub struct BinaryStatementBuilder<'p, 'd> {
    layout: &'p BinaryLayout<'d>,
    requirements: CsRequirementBuilder<'p>,
    locals: Cell<usize>,
}

impl<'p, 'd> BinaryStatementBuilder<'p, 'd> {
    pub fn new(layout: &'p BinaryLayout<'d>) -> Self {
        Self {
            layout,
            requirements: CsRequirementBuilder::new(layout.requirements()),
            locals: Cell::new(0),
        }
    }

    /// The class `name` with the properties of `fields`.
    pub fn create_owner(&self, name: String, fields: &FieldsPlan<'d>) -> CsOwner {
        CsOwner::new(
            self.layout.schema(),
            name,
            fields
                .properties()
                .into_iter()
                .map(|property| property.field),
        )
    }

    pub fn layout(&self) -> &'p BinaryLayout<'d> {
        self.layout
    }

    pub fn requirements(&self) -> &CsRequirementBuilder<'p> {
        &self.requirements
    }

    pub fn reset_locals(&self) {
        self.locals.set(0);
    }

    fn create_local(&self, base: &str) -> String {
        let index = self.locals.get();

        self.locals.set(index + 1);

        format!("{base}{index}")
    }

    fn write_in_field(
        &self,
        code: &mut CsCode,
        side: &str,
        position: usize,
        shape: &TypeShape<'_>,
        body: impl FnOnce(&mut CsCode),
    ) {
        if !self.layout.requirements().requires(shape) {
            body(code);

            return;
        }

        code.write_line(format!("{side}.Enter({position});"));
        body(code);
        code.write_line(format!("{side}.Exit();"));
    }

    fn requires_entries(&self, key: &TypeShape<'_>, value: &TypeShape<'_>) -> bool {
        self.layout.requirements().requires(key) || self.layout.requirements().requires(value)
    }

    fn write_item_loop(
        code: &mut CsCode,
        side: &str,
        requires: bool,
        head: String,
        body: impl FnOnce(&mut CsCode),
    ) {
        if requires {
            code.write_line(format!("{side}.Enter(-1);"));
        }

        code.write_block(head, |code| {
            if requires {
                code.write_line(format!("{side}.Advance();"));
            }

            body(code);
        });
        if requires {
            code.write_line(format!("{side}.Exit();"));
        }
    }

    /// Writes statements encoding `source` properties for fields in `plan`.
    pub fn write_fields(
        &self,
        code: &mut CsCode,
        plan: &FieldsPlan<'_>,
        owner: &CsOwner,
        source: &str,
    ) {
        for block in &plan.blocks {
            if block.since == 0 {
                self.write_block(code, block, owner, source);
            } else {
                code.write_block(format!("if ({WRITER}.Minor >= {})", block.since), |code| {
                    self.write_block(code, block, owner, source);
                });
            }
        }
    }

    fn write_block(&self, code: &mut CsCode, block: &BlockPlan<'_>, owner: &CsOwner, source: &str) {
        for byte in 0..block.flags.len() {
            let terms: Vec<String> = block
                .fields
                .iter()
                .flat_map(|field| {
                    Self::flag_terms(
                        &Property::of(self.layout.schema(), field, owner),
                        source,
                        byte,
                    )
                })
                .collect();

            if terms.is_empty() {
                code.write_line(format!("{WRITER}.WriteByte(0);"));
            } else {
                code.write_line(format!(
                    "{WRITER}.WriteByte((byte)({}));",
                    terms.join(" | ")
                ));
            }
        }

        for field in &block.fields {
            self.write_field(code, field, owner, source);
        }
    }

    fn flag_terms(property: &Property<'_, '_>, source: &str, byte: usize) -> Vec<String> {
        let access = format!("{source}.{}", property.cs.name);
        let present = || match property.cs.form() {
            PropertyForm::Both => format!("{access}.HasValue"),
            _ => format!("{access} != null"),
        };
        let non_null = || match property.cs.form() {
            PropertyForm::Both => format!("({access}.HasValue && {access}.Value != null)"),
            _ => format!("{access} != null"),
        };
        let flag = || match property.cs.form() {
            PropertyForm::Always => access.clone(),
            PropertyForm::Both => format!("({access}.HasValue && {access}.Value == true)"),
            PropertyForm::Present | PropertyForm::Nullable => format!("{access} == true"),
        };
        let presence = property.plan.presence;
        let value_flag = match property.plan.value {
            FieldValue::Flag(bit) => Some(bit),
            _ => None,
        };

        [
            presence.present.map(|bit| (bit, present())),
            presence.non_null.map(|bit| (bit, non_null())),
            value_flag.map(|bit| (bit, flag())),
        ]
        .into_iter()
        .flatten()
        .filter(|(bit, _)| bit.byte == byte)
        .map(|(bit, condition)| format!("({condition} ? {} : 0)", bit.mask))
        .collect()
    }

    fn write_field(&self, code: &mut CsCode, field: &FieldPlan<'_>, owner: &CsOwner, source: &str) {
        let ty = match &field.value {
            FieldValue::Flag(_) => return,
            FieldValue::Flatten { fields, .. } => {
                self.write_in_field(code, WRITER, field.position, &field.ty, |code| {
                    self.write_fields(code, fields, owner, source);
                });

                return;
            }
            FieldValue::Value(ty) => ty,
        };
        let property = Property::of(self.layout.schema(), field, owner);
        let access = format!("{source}.{}", property.cs.name);
        let value_type = ty.is_value_type();
        let (condition, value) = match property.cs.form() {
            PropertyForm::Always => (None, access.clone()),
            PropertyForm::Present | PropertyForm::Nullable => (
                Some(format!("{access} != null")),
                if value_type {
                    format!("{access}.Value")
                } else {
                    format!("{access}!")
                },
            ),
            PropertyForm::Both => (
                Some(format!("{access}.HasValue && {access}.Value != null")),
                if value_type {
                    format!("{access}.Value.Value")
                } else {
                    format!("{access}.Value!")
                },
            ),
        };

        self.write_in_field(
            code,
            WRITER,
            field.position,
            &field.ty,
            |code| match condition {
                None => self.write_value(code, ty, &value),
                Some(condition) => code.write_block(format!("if ({condition})"), |code| {
                    self.write_value(code, ty, &value);
                }),
            },
        );
    }

    /// Writes statements encoding C# expression `value` with `shape`.
    pub fn write_value(&self, code: &mut CsCode, shape: &TypeShape<'_>, value: &str) {
        match shape {
            TypeShape::Bool => code.write_line(format!("{WRITER}.WriteBool({value});")),
            TypeShape::Char => code.write_line(format!("{WRITER}.WriteChar({value});")),
            TypeShape::String(requirements) if !requirements.is_any() => code.write_line(format!(
                "{WRITER}.WriteValidatedString({value}, {});",
                self.requirements.create_string_arguments(requirements)
            )),
            TypeShape::String(_) => code.write_line(format!("{WRITER}.WriteString({value});")),
            TypeShape::Bytes(length) if !length.is_any() => code.write_line(format!(
                "{WRITER}.WriteValidatedBytes({value}, {});",
                CsRequirementBuilder::create_length_arguments(*length)
            )),
            TypeShape::Bytes(_) => code.write_line(format!("{WRITER}.WriteBytes({value});")),
            TypeShape::Number(kind, _) => {
                let value = match CsRequirementBuilder::resolve_bounds(*kind, shape) {
                    Some(bounds) => Self::generate_range_check(WRITER, *kind, value, &bounds),
                    None => value.to_owned(),
                };

                code.write_line(format!(
                    "{WRITER}.Write{}({value});",
                    kind.to_method_suffix()
                ));
            }
            TypeShape::Enumeration(name) => {
                code.write_line(format!(
                    "{}.Write({WRITER}, {value});",
                    name.to_enumeration_class_name()
                ));
            }
            TypeShape::Struct(_) | TypeShape::Union(_) => {
                code.write_line(format!("{value}.Write({WRITER});"));
            }
            TypeShape::Nullable(inner) => {
                let local = self.create_local("value");

                code.write_line(format!("var {local} = {value};"));
                code.write_block(format!("if ({local} == null)"), |code| {
                    code.write_line(format!("{WRITER}.WriteByte(0);"));
                });
                code.write_block("else", |code| {
                    code.write_line(format!("{WRITER}.WriteByte(1);"));

                    let present = if inner.is_value_type() {
                        format!("{local}.Value")
                    } else {
                        local.clone()
                    };

                    self.write_value(code, inner, &present);
                });
            }
            TypeShape::List(item, length) => {
                let items = self.create_local("items");
                let local = self.create_local("item");

                code.write_line(format!("var {items} = {value};"));
                code.write_line(Self::write_length(&format!("{items}.Count"), *length));
                Self::write_item_loop(
                    code,
                    WRITER,
                    self.layout.requirements().requires(item),
                    format!("foreach (var {local} in {items})"),
                    |code| {
                        self.write_value(code, item, &local);
                    },
                );
            }
            TypeShape::Record {
                key,
                value: item,
                length,
            } => {
                let record = self.create_local("record");
                let entry = self.create_local("entry");

                code.write_line(format!("var {record} = {value};"));
                code.write_line(Self::write_length(&format!("{record}.Count"), *length));
                Self::write_item_loop(
                    code,
                    WRITER,
                    self.requires_entries(key, item),
                    format!("foreach (var {entry} in {record})"),
                    |code| {
                        self.write_value(code, key, &format!("{entry}.Key"));
                        self.write_value(code, item, &format!("{entry}.Value"));
                    },
                );
            }
        }
    }

    /// Decodes `plan` fields into locals and returns local names in class property order.
    pub fn read_fields(
        &self,
        code: &mut CsCode,
        plan: &FieldsPlan<'_>,
        owner: &CsOwner,
    ) -> Vec<String> {
        let mut locals = Vec::new();

        for block in &plan.blocks {
            if block.since == 0 {
                locals.extend(self.read_block(code, block, owner, true));
                continue;
            }

            for field in Self::block_properties(block) {
                let property = Property::of(self.layout.schema(), field, owner);

                code.write_line(format!(
                    "{} {} = {};",
                    property.cs.format_type(),
                    Self::create_field_local(&property),
                    property.cs.format_absent()
                ));
            }

            let mut block_locals = Vec::new();

            code.write_block(format!("if ({READER}.Minor >= {})", block.since), |code| {
                block_locals = self.read_block(code, block, owner, false);
            });
            locals.extend(block_locals);
        }

        locals
    }

    fn block_properties<'b, 'e>(block: &'b BlockPlan<'e>) -> Vec<&'b FieldPlan<'e>> {
        let mut properties = Vec::new();

        for field in &block.fields {
            match &field.value {
                FieldValue::Flatten { fields, .. } => properties.extend(fields.properties()),
                _ => properties.push(field),
            }
        }

        properties
    }

    fn create_field_local(property: &Property<'_, '_>) -> String {
        format!("field{}", property.cs.name)
    }

    fn read_block(
        &self,
        code: &mut CsCode,
        block: &BlockPlan<'_>,
        owner: &CsOwner,
        declares: bool,
    ) -> Vec<String> {
        let flags: Vec<String> = block
            .flags
            .iter()
            .map(|mask| {
                let local = self.create_local("flags");

                code.write_line(format!("var {local} = {READER}.ReadFlags({mask});"));

                local
            })
            .collect();
        let mut locals = Vec::new();

        for field in &block.fields {
            if let FieldValue::Flatten { fields, .. } = &field.value {
                self.write_in_field(code, READER, field.position, &field.ty, |code| {
                    locals.extend(self.read_fields(code, fields, owner));
                });
                continue;
            }

            let property = Property::of(self.layout.schema(), field, owner);
            let local = Self::create_field_local(&property);

            self.write_in_field(code, READER, field.position, &field.ty, |code| {
                self.read_field(code, &property, &flags, &local, declares);
            });
            locals.push(local);
        }

        locals
    }

    fn read_field(
        &self,
        code: &mut CsCode,
        property: &Property<'_, '_>,
        flags: &[String],
        local: &str,
        declares: bool,
    ) {
        let assign = |value: String| {
            if declares {
                format!("{} {local} = {value};", property.cs.format_type())
            } else {
                format!("{local} = {value};")
            }
        };
        let presence = property.plan.presence;
        let inner_type = property.cs.inner().to_cs_type();

        if let FieldValue::Flag(bit) = property.plan.value {
            let flag = Self::is_set(flags, bit);
            let value = match property.cs.form() {
                PropertyForm::Always => flag,
                PropertyForm::Present => format!(
                    "{} ? {flag} : (bool?)null",
                    Self::is_set(flags, presence.present.expect("present"))
                ),
                PropertyForm::Nullable => format!(
                    "{} ? {flag} : (bool?)null",
                    Self::is_set(flags, presence.non_null.expect("non-null"))
                ),
                PropertyForm::Both => format!(
                    "{} ? new global::Typedef.Core.Values.Optional<bool?>({} ? {flag} : (bool?)null) : default",
                    Self::is_set(flags, presence.present.expect("present")),
                    Self::is_set(flags, presence.non_null.expect("non-null"))
                ),
            };

            code.write_line(assign(value));

            return;
        }

        let FieldValue::Value(ty) = &property.plan.value else {
            unreachable!("flattened fields are read in their place");
        };

        if property.cs.form() == PropertyForm::Always {
            if let Some(value) = self.read_expression(ty) {
                code.write_line(assign(value));
            } else {
                let read = self.create_local("value");

                self.read_value(code, ty, &read);
                code.write_line(assign(read));
            }

            return;
        }

        if declares {
            code.write_line(format!(
                "{} {local} = {};",
                property.cs.format_type(),
                match property.cs.form() {
                    PropertyForm::Both => "default",
                    _ => "null",
                }
            ));
        }

        let read_into = |code: &mut CsCode, wrap: &dyn Fn(String) -> String| {
            let read = self.create_local("value");

            self.read_value(code, ty, &read);
            code.write_line(format!("{local} = {};", wrap(read)));
        };

        match property.cs.form() {
            PropertyForm::Present => code.write_block(
                format!(
                    "if ({})",
                    Self::is_set(flags, presence.present.expect("present"))
                ),
                |code| {
                    read_into(code, &|read| read);
                },
            ),
            PropertyForm::Nullable => code.write_block(
                format!(
                    "if ({})",
                    Self::is_set(flags, presence.non_null.expect("non-null"))
                ),
                |code| {
                    read_into(code, &|read| read);
                },
            ),
            PropertyForm::Both => code.write_block(
                format!(
                    "if ({})",
                    Self::is_set(flags, presence.present.expect("present"))
                ),
                |code| {
                    code.write_block(
                        format!(
                            "if ({})",
                            Self::is_set(flags, presence.non_null.expect("non-null"))
                        ),
                        |code| {
                            read_into(code, &|read| {
                                format!("new global::Typedef.Core.Values.Optional<{inner_type}?>({read})")
                            });
                        },
                    );
                    code.write_block("else", |code| {
                        code.write_line(format!(
                            "{local} = new global::Typedef.Core.Values.Optional<{inner_type}?>(null);"
                        ));
                    });
                },
            ),
            PropertyForm::Always => unreachable!("read above"),
        }
    }

    /// Returns a C# decoding expression for `shape`, or `None` when statements are required.
    pub fn read_expression(&self, shape: &TypeShape<'_>) -> Option<String> {
        Some(match shape {
            TypeShape::Bool => format!("{READER}.ReadBool()"),
            TypeShape::Char => format!("{READER}.ReadChar()"),
            TypeShape::String(requirements) if !requirements.is_any() => {
                format!(
                    "{READER}.ReadValidatedString({})",
                    self.requirements.create_string_arguments(requirements)
                )
            }
            TypeShape::String(_) => format!("{READER}.ReadString()"),
            TypeShape::Bytes(length) if !length.is_any() => {
                format!(
                    "{READER}.ReadValidatedBytes({})",
                    CsRequirementBuilder::create_length_arguments(*length)
                )
            }
            TypeShape::Bytes(_) => format!("{READER}.ReadBytes()"),
            TypeShape::Number(kind, _) => {
                let value = format!("{READER}.Read{}()", kind.to_method_suffix());

                match CsRequirementBuilder::resolve_bounds(*kind, shape) {
                    Some(bounds) => Self::generate_range_check(READER, *kind, &value, &bounds),
                    None => value,
                }
            }
            TypeShape::Struct(name) | TypeShape::Union(name) => {
                format!("{}.Read({READER})", name.to_pascal_name())
            }
            TypeShape::Enumeration(name) => {
                format!("{}.Read({READER})", name.to_enumeration_class_name())
            }
            TypeShape::Nullable(inner) => {
                let value = self.read_expression(inner)?;

                format!(
                    "{READER}.ReadBool() ? ({}?){value} : null",
                    inner.to_cs_type()
                )
            }
            TypeShape::List(..) | TypeShape::Record { .. } => return None,
        })
    }

    /// Writes statements decoding `shape` into new local `target`.
    pub fn read_value(&self, code: &mut CsCode, shape: &TypeShape<'_>, target: &str) {
        if let Some(value) = self.read_expression(shape) {
            code.write_line(format!("var {target} = {value};"));

            return;
        }

        match shape {
            TypeShape::List(item, length) => {
                let count = self.create_local("count");
                let index = self.create_local("index");

                code.write_line(format!(
                    "var {target} = new global::System.Collections.Generic.List<{}>();",
                    item.to_cs_type()
                ));
                code.write_line(format!("var {count} = {};", Self::read_length(*length)));
                Self::write_item_loop(
                    code,
                    READER,
                    self.layout.requirements().requires(item),
                    format!("for (var {index} = 0; {index} < {count}; {index}++)"),
                    |code| match self.read_expression(item) {
                        Some(value) => code.write_line(format!("{target}.Add({value});")),
                        None => {
                            let local = self.create_local("item");

                            self.read_value(code, item, &local);
                            code.write_line(format!("{target}.Add({local});"));
                        }
                    },
                );
            }
            TypeShape::Record {
                key: key_shape,
                value: item,
                length,
            } => {
                let count = self.create_local("count");
                let index = self.create_local("index");
                let key = self.create_local("key");

                code.write_line(format!(
                    "var {target} = new global::System.Collections.Generic.Dictionary<{}, {}>();",
                    key_shape.to_cs_type(),
                    item.to_cs_type()
                ));
                code.write_line(format!("var {count} = {};", Self::read_length(*length)));
                Self::write_item_loop(
                    code,
                    READER,
                    self.requires_entries(key_shape, item),
                    format!("for (var {index} = 0; {index} < {count}; {index}++)"),
                    |code| {
                        self.read_value(code, key_shape, &key);

                        let local = self.create_local("item");

                        self.read_value(code, item, &local);
                        code.write_line(format!("{target}[{key}] = {local};"));
                    },
                );
            }
            TypeShape::Nullable(inner) => {
                code.write_line(format!("{} {target} = null;", shape.to_cs_type()));
                code.write_block(format!("if ({READER}.ReadBool())"), |code| {
                    let local = self.create_local("value");

                    self.read_value(code, inner, &local);
                    code.write_line(format!("{target} = {local};"));
                });
            }
            _ => unreachable!("the other values are read by an expression"),
        }
    }

    fn is_set(flags: &[String], bit: Bit) -> String {
        format!("({} & {}) != 0", flags[bit.byte], bit.mask)
    }
}
