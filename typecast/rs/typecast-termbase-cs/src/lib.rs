use std::cell::Cell;

use typecast_termbase_layout::{FieldsPlan, TermbaseLayout, TypeContent, VariantPlan};
use typedef_cs::{CsCode, CsCodec, CsNumber, CsOwner, CsProperty, CsText, CsType};
use typedef_schema::{TypeDeclaration, TypeShape, Variant};

pub struct TermbaseCodec<'a> {
    layout: &'a TermbaseLayout<'a>,
    locals: Cell<usize>,
}

impl<'a> TermbaseCodec<'a> {
    const ERRORS: &'static str = "global::Typecast.Binary.Errors";
    const READER: &'static str = "global::Typecast.Termbase.Read.TermbaseReader";
    const WRITER: &'static str = "global::Typecast.Termbase.Write.TermbaseWriter";

    pub fn new(layout: &'a TermbaseLayout<'a>) -> Self {
        Self {
            layout,
            locals: Cell::new(0),
        }
    }

    fn create_local(&self, base: &str) -> String {
        let index = self.locals.get();

        self.locals.set(index + 1);

        format!("{base}{index}")
    }

    fn create_owner(&self, name: String, fields: &FieldsPlan<'_>) -> CsOwner {
        CsOwner::new(
            self.layout.schema(),
            name,
            fields.fields().map(|field| field.field),
        )
    }

    fn find_variant_plan(&self, union: &TypeDeclaration, variant: &Variant) -> &'a VariantPlan<'a> {
        let Some(TypeContent::Union(variants)) =
            self.layout.find_type(&union.name).map(|plan| &plan.content)
        else {
            unreachable!("`union` is a union");
        };

        variants
            .iter()
            .find(|plan| plan.variant.name == variant.name)
            .expect("the layout has every variant")
    }

    fn write_fields(
        &self,
        code: &mut CsCode,
        fields: &FieldsPlan<'_>,
        owner: &CsOwner,
        source: &str,
    ) {
        for field in fields.fields() {
            let value = format!(
                "{source}.{}",
                CsProperty::new(self.layout.schema(), field.field, owner).name
            );

            if field.is_unit_list {
                code.write_line(format!("writer.WriteUnits({value});"));
            } else {
                self.write_value(code, &field.ty, &value);
            }
        }
    }

    fn read_fields(
        &self,
        code: &mut CsCode,
        fields: &FieldsPlan<'_>,
        owner: &CsOwner,
    ) -> Vec<String> {
        fields
            .fields()
            .map(|field| {
                let local = format!(
                    "field{}",
                    CsProperty::new(self.layout.schema(), field.field, owner).name
                );

                code.write_line(format!("reader.EnterField(\"{}\");", field.field.name));

                let value = match (&field.ty, field.is_unit_list) {
                    (TypeShape::List(item, _), true) => {
                        let TypeShape::Number(kind, _) = **item else {
                            unreachable!("the layout checks unit lists");
                        };

                        format!("reader.ReadUnits{}()", kind.to_method_suffix())
                    }
                    (shape, _) => self.read_value(code, shape),
                };

                code.write_line(format!("{} {local} = {value};", field.ty.to_cs_type()));
                code.write_line("reader.Exit();");

                local
            })
            .collect()
    }

    fn write_value(&self, code: &mut CsCode, shape: &TypeShape<'_>, value: &str) {
        match shape {
            TypeShape::Bool => code.write_line(format!("writer.WriteBool({value});")),
            TypeShape::Number(kind, _) => {
                code.write_line(format!("writer.Write{}({value});", kind.to_method_suffix()));
            }
            TypeShape::String(_) => code.write_line(format!("writer.WriteString({value});")),
            TypeShape::Enumeration(name) | TypeShape::Struct(name) | TypeShape::Union(name) => {
                code.write_line(format!(
                    "{}.Write(writer, {value});",
                    name.to_codec_class_name()
                ));
            }
            TypeShape::List(item, _) => {
                let items = self.create_local("items");
                let local = self.create_local("item");

                code.write_line(format!("var {items} = {value};"));
                code.write_line(format!("writer.WriteLength({items}.Count);"));
                code.write_block(format!("foreach (var {local} in {items})"), |code| {
                    self.write_value(code, item, &local);
                });
            }
            _ => unreachable!("the layout checks the field types"),
        }
    }

    fn read_value(&self, code: &mut CsCode, shape: &TypeShape<'_>) -> String {
        match shape {
            TypeShape::Bool => "reader.ReadBool()".to_owned(),
            TypeShape::Number(kind, _) => format!("reader.Read{}()", kind.to_method_suffix()),
            TypeShape::String(_) => "reader.ReadString()".to_owned(),
            TypeShape::Enumeration(name) | TypeShape::Struct(name) | TypeShape::Union(name) => {
                format!("{}.Read(reader)", name.to_codec_class_name())
            }
            TypeShape::List(item, _) => {
                let items = self.create_local("items");
                let count = self.create_local("count");
                let index = self.create_local("index");

                code.write_line(format!("var {count} = reader.ReadLength();"));
                code.write_line(format!(
                    "var {items} = new global::System.Collections.Generic.List<{}>(global::System.Math.Min({count}, reader.UnreadValues));",
                    item.to_cs_type()
                ));
                code.write_block(
                    format!("for (var {index} = 0; {index} < {count}; {index}++)"),
                    |code| {
                        code.write_line(format!("reader.EnterItem({index});"));

                        let value = self.read_value(code, item);

                        code.write_line(format!("{items}.Add({value});"));
                        code.write_line("reader.Exit();");
                    },
                );

                items
            }
            _ => unreachable!("the layout checks the field types"),
        }
    }
}

impl CsCodec for TermbaseCodec<'_> {
    fn write_struct_members(&self, code: &mut CsCode, declaration: &TypeDeclaration) {
        let fields = self.layout.find_struct_fields(&declaration.name);
        let name = declaration.name.to_pascal_name();
        let owner = self.create_owner(name.clone(), fields);

        code.write_line("");
        code.write_block(
            format!(
                "public static void Write({} writer, {name} value)",
                Self::WRITER
            ),
            |code| {
                self.locals.set(0);
                self.write_fields(code, fields, &owner, "value");
            },
        );
        code.write_line("");
        code.write_block(
            format!("public static {name} Read({} reader)", Self::READER),
            |code| {
                self.locals.set(0);

                let locals = self.read_fields(code, fields, &owner);

                code.write_line(format!("return new {name}({});", locals.join(", ")));
            },
        );
    }

    fn write_union_members(&self, code: &mut CsCode, declaration: &TypeDeclaration) {
        let Some(TypeContent::Union(variants)) = self
            .layout
            .find_type(&declaration.name)
            .map(|plan| &plan.content)
        else {
            unreachable!("`declaration` is a union");
        };
        let name = declaration.name.to_pascal_name();
        let errors = Self::ERRORS;

        code.write_line("");
        code.write_block(
            format!(
                "public static void Write({} writer, {name} value)",
                Self::WRITER
            ),
            |code| {
                code.write_block("switch (value)", |code| {
                    for variant in variants {
                        code.write_line(format!(
                            "case {name}.{} variant: {}.Write(writer, variant); return;",
                            variant.variant.name.to_pascal_name(),
                            variant.variant.name.to_codec_class_name()
                        ));
                    }

                    code.write_line(
                        "default: throw new global::System.ArgumentNullException(nameof(value));",
                    );
                });
            },
        );
        code.write_line("");
        code.write_block(
            format!("public static {name} Read({} reader)", Self::READER),
            |code| {
                code.write_line("var index = reader.ReadU32();");
                code.write_block("try", |code| {
                    code.write_block("switch (index)", |code| {
                        for variant in variants {
                            code.write_line(format!(
                                "case {}: return {}.Read(reader);",
                                variant.index,
                                variant.variant.name.to_codec_class_name()
                            ));
                        }

                        code.write_line(format!(
                            "default: throw new {errors}.DecodeException($\"no variant {{index}} of `{name}`\");"
                        ));
                    });
                });
                code.write_block("catch (global::Typecast.Termbase.FieldException error)", |code| {
                    code.write_line("throw error.WithVariant(index);");
                });
            },
        );
    }

    fn write_variant_members(&self, code: &mut CsCode, union: &TypeDeclaration, variant: &Variant) {
        let plan = self.find_variant_plan(union, variant);
        let owner = self.create_owner(variant.name.to_pascal_name(), &plan.fields);
        let name = format!(
            "{}.{}",
            union.name.to_pascal_name(),
            variant.name.to_pascal_name()
        );
        let errors = Self::ERRORS;

        code.write_line("");
        code.write_block(
            format!(
                "public static void Write({} writer, {name} value)",
                Self::WRITER
            ),
            |code| {
                self.locals.set(0);

                if plan.since > 0 {
                    code.write_block(format!("if (writer.Minor < {})", plan.since), |code| {
                        code.write_line(format!(
                            "throw new {errors}.EncodeException({errors}.EncodeFailure.Unavailable);"
                        ));
                    });
                }

                code.write_line(format!("writer.WriteU32({});", plan.index));
                self.write_fields(code, &plan.fields, &owner, "value");
            },
        );
        code.write_line("");
        code.write_block(
            format!("public static {name} Read({} reader)", Self::READER),
            |code| {
                self.locals.set(0);

                let locals = self.read_fields(code, &plan.fields, &owner);

                code.write_line(format!("return new {name}({});", locals.join(", ")));
            },
        );
    }

    fn write_enumeration_members(&self, code: &mut CsCode, declaration: &TypeDeclaration) {
        let Some(TypeContent::Enumeration(members)) = self
            .layout
            .find_type(&declaration.name)
            .map(|plan| &plan.content)
        else {
            unreachable!("`declaration` is an enumeration");
        };
        let name = declaration.name.to_pascal_name();

        code.write_line("");
        code.write_block(
            format!(
                "public static void Write({} writer, {name} value)",
                Self::WRITER
            ),
            |code| code.write_line("writer.WriteU32((uint)value);"),
        );
        code.write_line("");
        code.write_block(
            format!("public static {name} Read({} reader)", Self::READER),
            |code| {
                code.write_line("var value = reader.ReadU32();");
                code.write_block("switch (value)", |code| {
                    let cases: Vec<String> = members
                        .iter()
                        .map(|member| format!("case {}:", member.value))
                        .collect();

                    code.write_line(format!("{} return ({name})value;", cases.join(" ")));
                    code.write_line(format!(
                        "default: throw reader.CreateException($\"is {{value}}, not a member of `{}`\");",
                        declaration.name
                    ));
                });
            },
        );
    }
}
