use std::collections::BTreeSet;
use std::fmt;

use typecast_termbase_layout::{FieldsPlan, TermbaseLayout, TypeContent, TypePlan};
use typedef_schema::{Name, TypeShape};

use crate::code::GreyScriptCode;

/// `GreyScript` encoders and decoders of the termbase codec for chosen unions of a schema: a module that imports the
/// helpers of [`Self::RUNTIME`] under the name `termbase` and exports the schema's enumerations as `enum` declarations,
/// `encode_<variant>` functions of the encoded unions (`encode_<union>_<variant>` for a variant name that two encoded
/// unions share) and `decode_<union>` functions of the decoded ones, which return the list of values a line carries,
/// with `type` declarations of the decoded values. It uses Greybel's syntax
/// features; the functions never read `self`, so a program may bind them to variables.
///
/// An encoder returns the variant's numbers, joined with commas by native `join` calls, and its strings, as a list of
/// two texts. Its parameters are the values in field order: a struct field of a variant becomes one parameter per
/// field of the struct, `<field>_<struct field>`, and a struct in a list is a list of its fields in their recorded
/// order. A unit list may also be a string of its units. Enumeration values are numbers, the members of their `enum`;
/// decoded variant kinds are their `snake_case` names.
pub struct GreyScriptCodec<'a> {
    pub(crate) layout: &'a TermbaseLayout<'a>,
    minor: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsupportedItem(pub String);

impl fmt::Display for UnsupportedItem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "the GreyScript codec doesn't support {}", self.0)
    }
}

impl std::error::Error for UnsupportedItem {}

impl<'a> GreyScriptCodec<'a> {
    /// The helpers of [`Self::RUNTIME`] the generated code calls, read once into module variables prefixed with `_`.
    const HELPERS: &[&str] = &["units"];
    pub(crate) const MODULE: &str = "termbase";
    const RESERVED_NAMES: &[&str] = &[
        "and", "break", "continue", "else", "end", "false", "for", "function", "globals", "if",
        "in", "isa", "locals", "new", "not", "null", "or", "outer", "params", "return", "self",
        "super", "then", "true", "while",
    ];
    /// The schema-independent helpers as a map named `termbase`, for a module of its own.
    pub const RUNTIME: &str = include_str!("runtime.src");

    #[must_use]
    pub const fn new(layout: &'a TermbaseLayout<'a>, minor: u16) -> Self {
        Self { layout, minor }
    }

    pub fn generate(
        &self,
        encoder_unions: &[&str],
        decoder_unions: &[&str],
    ) -> Result<String, UnsupportedItem> {
        let mut code = GreyScriptCode::default();
        let mut decoder_declarations = BTreeSet::new();

        for name in decoder_unions {
            self.collect_declarations(
                &TypeShape::Union(self.find_union(name)?.name()),
                &mut decoder_declarations,
            );
        }

        code.write_line(&format!(
            "const {{ {} }} = {}",
            Self::HELPERS
                .iter()
                .map(|helper| format!("{helper} as _{helper}"))
                .collect::<Vec<_>>()
                .join(", "),
            Self::MODULE
        ));
        code.write_line(&format!("export MINOR = {}", self.minor));

        if !encoder_unions.is_empty() {
            code.write_line("");
            code.write_line("// The numbers and the strings of an encoded value.");
            code.write_line("type Encoded = [string, string]");
        }

        self.write_enumerations(&mut code, &decoder_declarations);

        let shared_variants = self.find_duplicate_variants(encoder_unions)?;

        for name in encoder_unions {
            code.write_line("");
            self.write_encoders(&mut code, self.find_union(name)?, &shared_variants)?;
        }

        for name in decoder_unions {
            code.write_line("");
            self.write_decoder(&mut code, self.find_union(name)?, &decoder_declarations)?;
        }

        Ok(code.into_text())
    }

    /// The variant names that more than one of `unions` has, whose encoders are named after their union too.
    fn find_duplicate_variants(
        &self,
        unions: &[&str],
    ) -> Result<BTreeSet<String>, UnsupportedItem> {
        let mut names = BTreeSet::new();
        let mut duplicates = BTreeSet::new();

        for name in unions {
            let TypeContent::Union(variants) = &self.find_union(name)?.content else {
                unreachable!("find_union returns unions");
            };

            for variant in variants {
                if !names.insert(variant.variant.name.clone()) {
                    duplicates.insert(variant.variant.name.clone());
                }
            }
        }

        Ok(duplicates)
    }

    pub(crate) fn find_union(&self, name: &str) -> Result<&'a TypePlan<'a>, UnsupportedItem> {
        self.layout
            .find_type(name)
            .filter(|plan| matches!(plan.content, TypeContent::Union(_)))
            .ok_or_else(|| UnsupportedItem(format!("`{name}`, which isn't a union of the schema")))
    }

    pub(crate) fn find_struct_fields(&self, name: &str) -> &'a FieldsPlan<'a> {
        self.layout.find_struct_fields(name)
    }

    pub(crate) fn to_snake(name: &str) -> Result<String, UnsupportedItem> {
        let snake = if name.chars().next().is_some_and(char::is_uppercase) {
            Name::from_pascal(name).to_snake()
        } else {
            name.to_owned()
        };

        if Self::RESERVED_NAMES.contains(&snake.as_str()) {
            return Err(UnsupportedItem(format!(
                "the name `{snake}`, which GreyScript reserves"
            )));
        }

        Ok(snake)
    }

    pub(crate) fn to_constant(name: &str) -> String {
        Name::from_pascal(name).to_snake().to_ascii_uppercase()
    }

    /// The structs and enumerations a value of `shape` contains, the declaration of `shape` included.
    fn collect_declarations(&self, shape: &TypeShape<'a>, names: &mut BTreeSet<String>) {
        match shape {
            TypeShape::List(item, _) | TypeShape::Nullable(item) => {
                self.collect_declarations(item, names);
            }
            TypeShape::Enumeration(name) => {
                names.insert((*name).to_owned());
            }
            TypeShape::Struct(name) => {
                if names.insert((*name).to_owned()) {
                    for field in self.find_struct_fields(name).fields() {
                        self.collect_declarations(&field.ty, names);
                    }
                }
            }
            TypeShape::Union(name) => {
                let Some(TypeContent::Union(variants)) =
                    self.layout.find_type(name).map(|plan| &plan.content)
                else {
                    return;
                };

                for field in variants.iter().flat_map(|variant| variant.fields.fields()) {
                    self.collect_declarations(&field.ty, names);
                }
            }
            _ => {}
        }
    }

    /// Every enumeration of the schema as an exported `enum`, so programs can name members such as keys that no field
    /// contains. A decoded enumeration also gets `<NAME>_NAMES`, its members' names by value, which decoders check
    /// values against.
    fn write_enumerations(
        &self,
        code: &mut GreyScriptCode,
        decoder_declarations: &BTreeSet<String>,
    ) {
        for plan in self.layout.types() {
            let TypeContent::Enumeration(members) = &plan.content else {
                continue;
            };
            let name = plan.name();

            code.write_line("");
            code.write_comment(plan.declaration.docs.lines());
            code.write_block(&format!("enum {name}"), "end enum", |code| {
                for member in members {
                    code.write_comment(member.member.docs.lines());
                    code.write_line(&format!("{} = {}", member.member.name, member.value));
                }
            });
            code.write_line("// @ignore self-assignment");
            code.write_line(&format!("export {name} = {name}"));

            if decoder_declarations.contains(name) {
                let names: Vec<String> = members
                    .iter()
                    .map(|member| format!("{}: \"{}\"", member.value, member.member.name))
                    .collect();

                code.write_line(&format!(
                    "{}_NAMES = {{{}}}",
                    Self::to_constant(name),
                    names.join(", ")
                ));
            }
        }
    }
}
