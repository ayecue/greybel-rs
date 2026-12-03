use std::fmt;

use typecast_binary_layout::{BinaryLayout, FlagWidth, TypeContent, TypePlan};
use typedef_schema::{Name, NumberKind, TypeShape};

use crate::code::GreyScriptCode;

/// `GreyScript` encoders and decoders of the termbase codec for chosen unions of a schema: a map that inherits the
/// helpers of the `termbase` map of [`Self::RUNTIME`] (`new termbase`), with `encode_<variant>` functions of the
/// encoded unions and `decode_<union>` functions of the decoded ones. The code reads `termbase` as a variable, so the
/// module that contains it imports the runtime under that name, and uses Greybel's destructuring syntax. A struct field of a variant becomes one parameter per field of the
/// struct, `<field>_<struct field>`; a struct in a list is a list of its fields in their recorded order. A list may
/// also contain its items already encoded, as strings; a list of numbers may be one string of encoded items, which
/// counts one item per character. Enumeration members and decoded variant kinds are their `snake_case` names.
pub struct GreyScriptCodec<'a> {
    pub(crate) layout: &'a BinaryLayout<'a>,
    minor: u16,
    pub(crate) name: String,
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
    pub(crate) const FIRST_CHARACTER: u32 = 16_384;
    pub const FLAG_WIDTH: FlagWidth = FlagWidth::new(15);
    /// The helpers of [`Self::RUNTIME`] the generated code calls, read once into module variables prefixed with `_`.
    const HELPERS: &[&str] = &[
        "uint",
        "int",
        "text",
        "read_byte",
        "read_uint",
        "read_int",
        "read_text",
        "read_unit",
    ];
    pub(crate) const MODULE: &str = "termbase";
    const RESERVED_NAMES: &[&str] = &[
        "and", "break", "continue", "else", "end", "false", "for", "function", "globals", "if",
        "in", "isa", "locals", "new", "not", "null", "or", "outer", "params", "return", "self",
        "super", "then", "true", "while",
    ];
    /// The schema-independent helpers as a map named `termbase`, for a module of its own.
    pub const RUNTIME: &str = include_str!("runtime.src");
    pub(crate) const SINGLE_UNIT_VALUE_COUNT: u32 = 16_384;

    /// # Panics
    ///
    /// When `layout` has another flag width than [`Self::FLAG_WIDTH`].
    #[must_use]
    pub fn new(layout: &'a BinaryLayout<'a>, minor: u16, name: &str) -> Self {
        assert_eq!(
            layout.flag_width(),
            Self::FLAG_WIDTH,
            "the layout has termbase's flag width"
        );

        Self {
            layout,
            minor,
            name: name.to_owned(),
        }
    }

    pub fn generate(
        &self,
        encoder_unions: &[&str],
        decoder_unions: &[&str],
    ) -> Result<String, UnsupportedItem> {
        let mut code = GreyScriptCode::default();

        code.write_line(&format!("{} = new {}", self.name, Self::MODULE));
        code.write_line(&format!(
            "const {{ {} }} = {}",
            Self::HELPERS
                .iter()
                .map(|helper| format!("{helper} as _{helper}"))
                .collect::<Vec<_>>()
                .join(", "),
            Self::MODULE
        ));
        code.write_line(&format!("{}.MINOR = {}", self.name, self.minor));
        code.write_line("");
        self.write_enumerations(&mut code, encoder_unions.iter().chain(decoder_unions))?;

        for name in encoder_unions {
            code.write_line("");
            self.write_encoders(&mut code, self.find_union(name)?)?;
        }

        for name in decoder_unions {
            code.write_line("");
            self.write_decoder(&mut code, self.find_union(name)?)?;
        }

        Ok(code.into_text())
    }

    pub(crate) fn find_union(&self, name: &str) -> Result<&'a TypePlan<'a>, UnsupportedItem> {
        self.layout
            .find_type(name)
            .filter(|plan| matches!(plan.content, TypeContent::Union(_)))
            .ok_or_else(|| UnsupportedItem(format!("`{name}`, which isn't a union of the schema")))
    }

    pub(crate) fn find_plan(&self, name: &str) -> &'a TypePlan<'a> {
        self.layout
            .find_type(name)
            .expect("the schema declares the types its fields name")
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

    pub(crate) fn is_signed(kind: NumberKind) -> Result<bool, UnsupportedItem> {
        match kind {
            NumberKind::U8 | NumberKind::U16 | NumberKind::U32 | NumberKind::U64 => Ok(false),
            NumberKind::I8 | NumberKind::I16 | NumberKind::I32 | NumberKind::I64 => Ok(true),
            NumberKind::F32 | NumberKind::F64 | NumberKind::Fixed32 | NumberKind::Fixed64 => Err(
                UnsupportedItem(format!("{kind:?} numbers; use integers in fixed point")),
            ),
        }
    }

    fn write_enumerations<'n>(
        &self,
        code: &mut GreyScriptCode,
        unions: impl Iterator<Item = &'n &'n str>,
    ) -> Result<(), UnsupportedItem> {
        let mut names = Vec::new();

        for union in unions {
            self.collect_enumerations(self.find_union(union)?, &mut names);
        }

        for name in names {
            let TypeContent::Enumeration(members) = &self.find_plan(name).content else {
                continue;
            };
            let constant = Self::to_constant(name);
            let mut entries = Vec::new();
            let mut values = Vec::new();

            for member in members {
                let snake = Self::to_snake(&member.member.name)?;

                entries.push(format!("\"{snake}\": {}", member.value));
                values.push(format!("{}: \"{snake}\"", member.value));
            }

            code.write_line(&format!(
                "{}.{constant}_MEMBERS = {{{}}}",
                self.name,
                entries.join(", ")
            ));
            code.write_line(&format!(
                "{}.{constant}_NAMES = {{{}}}",
                self.name,
                values.join(", ")
            ));
        }

        Ok(())
    }

    fn collect_enumerations(&self, plan: &'a TypePlan<'a>, names: &mut Vec<&'a str>) {
        let mut shapes = Vec::new();

        match &plan.content {
            TypeContent::Struct(fields) => shapes.extend(fields.fields().map(|field| &field.ty)),
            TypeContent::Union(variants) => {
                for variant in variants {
                    match &variant.payload {
                        typecast_binary_layout::PayloadPlan::Unit => {}
                        typecast_binary_layout::PayloadPlan::Value(shape) => shapes.push(shape),
                        typecast_binary_layout::PayloadPlan::Fields(fields) => {
                            shapes.extend(fields.fields().map(|field| &field.ty));
                        }
                    }
                }
            }
            TypeContent::Enumeration(_) => {}
        }

        for shape in shapes {
            self.collect_shape_enumerations(shape, names);
        }
    }

    fn collect_shape_enumerations(&self, shape: &TypeShape<'a>, names: &mut Vec<&'a str>) {
        match shape {
            TypeShape::Enumeration(name) if !names.contains(name) => names.push(name),
            TypeShape::Struct(name) | TypeShape::Union(name) => {
                self.collect_enumerations(self.find_plan(name), names);
            }
            TypeShape::List(item, _) | TypeShape::Nullable(item) => {
                self.collect_shape_enumerations(item, names);
            }
            _ => {}
        }
    }
}
