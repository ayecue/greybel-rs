use typedef_cs::{CsCode, CsProperty, CsText, CsType, PropertyForm};
use typedef_schema::{Name, TypeShape};

use super::{JsonCodec, READER, WRITER};

const SCOPE: &str = "scope";
const FIELD_PREFIX: &str = "field";

impl JsonCodec<'_> {
    /// Declares a static codec field of each property, which `WriteJson` and `ReadJson` use.
    pub(super) fn write_codec_fields(&self, code: &mut CsCode, properties: &[CsProperty<'_>]) {
        for property in properties {
            let shape = Self::resolve_codec_shape(property);

            code.write_line(format!(
                "private static readonly global::Typecast.Json.Values.IJsonCodec<{}> {} = {};",
                shape.to_cs_type(),
                Self::to_codec_field(property),
                self.map_codec(shape)
            ));
        }
    }

    /// Writes the object of `properties` with an entry for each present field the writer's minor declares.
    pub(super) fn write_object(&self, code: &mut CsCode, properties: &[CsProperty<'_>]) {
        code.write_line(format!("{WRITER}.BeginObject();"));

        for property in properties {
            match self.additions.resolve_field_minor(property.field) {
                0 => Self::write_entry(code, property),
                since => code.write_block(format!("if ({WRITER}.Minor >= {since})"), |code| {
                    Self::write_entry(code, property);
                }),
            }
        }

        code.write_line(format!("{WRITER}.EndObject();"));
    }

    fn write_entry(code: &mut CsCode, property: &CsProperty<'_>) {
        let key = format!("{WRITER}.WriteKey(\"{}\");", Self::to_key(property));
        let value = format!("this.{}", property.name);
        let codec = Self::to_codec_field(property);

        match property.form() {
            PropertyForm::Always | PropertyForm::Nullable => {
                code.write_line(key);
                code.write_line(format!("{codec}.Write({WRITER}, {value});"));
            }
            PropertyForm::Present => {
                let present = if property.inner().is_value_type() {
                    format!("{value}.Value")
                } else {
                    value.clone()
                };

                code.write_block(format!("if ({value} != null)"), |code| {
                    code.write_line(key);
                    code.write_line(format!("{codec}.Write({WRITER}, {present});"));
                });
            }
            PropertyForm::Both => {
                code.write_block(format!("if ({value}.HasValue)"), |code| {
                    code.write_line(key);
                    code.write_line(format!("{codec}.Write({WRITER}, {value}.Value);"));
                });
            }
        }
    }

    /// Reads the entries of the object at the reader, the fields of `name`, in one pass into locals, and returns the
    /// constructor arguments in class property order: each field's value, or the default of an absent field. A
    /// required field without an entry fails at the object.
    pub(super) fn read_fields(
        code: &mut CsCode,
        properties: &[CsProperty<'_>],
        name: &str,
    ) -> Vec<String> {
        code.write_line(format!("var {SCOPE} = {READER}.BeginObject();"));

        for property in properties {
            let local = Self::to_local(property);

            code.write_line(format!("{} {local} = default!;", property.format_type()));
            code.write_line(format!("var has{local} = false;"));
        }

        code.write_block(
            format!("while ({READER}.ReadNextKey(ref {SCOPE}, out var key))"),
            |code| {
                code.write_block("switch (key)", |code| {
                    for property in properties {
                        let local = Self::to_local(property);

                        code.write_block(
                            format!("case {}:", Self::to_key(property).to_string_literal()),
                            |code| {
                                code.write_block(format!("if (has{local})"), |code| {
                                    code.write_line(format!(
                                        "throw {READER}.FailDuplicateKey(key);"
                                    ));
                                });
                                code.write_line(format!(
                                    "{local} = {};",
                                    Self::read_property(property)
                                ));
                                code.write_line(format!("has{local} = true;"));
                                code.write_line("break;");
                            },
                        );
                    }

                    code.write_block("default:", |code| {
                        code.write_block(format!("if ({READER}.RejectsUnknownFields)"), |code| {
                            code.write_line(format!(
                                "throw {READER}.FailUnknownField(key, {});",
                                name.to_string_literal()
                            ));
                        });
                        code.write_line(format!("{READER}.SkipEntry(ref {SCOPE}, key);"));
                        code.write_line("break;");
                    });
                });
            },
        );

        properties
            .iter()
            .map(|property| {
                let local = Self::to_local(property);

                if property.is_omittable() {
                    return format!("has{local} ? {local} : {}", property.format_absent());
                }

                code.write_block(format!("if (!has{local})"), |code| {
                    code.write_line(format!(
                        "throw {READER}.FailMissingField({SCOPE}.Offset, {});",
                        Self::to_key(property).to_string_literal()
                    ));
                });

                local
            })
            .collect()
    }

    fn read_property(property: &CsProperty<'_>) -> String {
        let codec = Self::to_codec_field(property);

        match property.form() {
            PropertyForm::Both => format!(
                "new global::Typedef.Core.Values.Optional<{}?>({codec}.Read({READER}))",
                property.inner().to_cs_type()
            ),
            _ => format!("{codec}.Read({READER})"),
        }
    }

    /// The shape the codec of `property` reads and writes: a present value of an optional field, else the field's.
    fn resolve_codec_shape<'p>(property: &'p CsProperty<'_>) -> &'p TypeShape<'p> {
        match property.form() {
            PropertyForm::Always | PropertyForm::Present => property.inner(),
            PropertyForm::Nullable | PropertyForm::Both => &property.shape,
        }
    }

    fn to_codec_field(property: &CsProperty<'_>) -> String {
        format!("Json{}Codec", property.name)
    }

    fn to_local(property: &CsProperty<'_>) -> String {
        format!(
            "{FIELD_PREFIX}{}",
            Name::of_snake(&property.field.name).to_pascal()
        )
    }

    fn to_key(property: &CsProperty<'_>) -> String {
        Name::of_snake(&property.field.name).to_camel()
    }
}
