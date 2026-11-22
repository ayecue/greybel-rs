mod patterns;

use patterns::PatternTableEncoding;
use typedef_cs::{CsCode, CsFloat, CsNumber};
use typedef_schema::{
    Length, NumberKind, PatternTable, RequirementTable, Schema, StringRequirementContainer,
    TypeShape, Value,
};

const PATTERNS: &str = "Patterns";

/// The arguments that pass a schema's requirements to the runtime: length and number bounds, and the `Patterns`
/// class of string patterns, which every codec's generated code shares.
pub struct CsRequirementBuilder<'t> {
    requirements: &'t RequirementTable<'t>,
}

impl<'t> CsRequirementBuilder<'t> {
    pub fn new(requirements: &'t RequirementTable<'t>) -> Self {
        Self { requirements }
    }

    pub fn requires(&self, shape: &TypeShape<'_>) -> bool {
        self.requirements.requires(shape)
    }

    /// Writes the `Patterns` class with the compiled pattern of each string pattern.
    pub fn generate_patterns(&self, code: &mut CsCode) {
        let patterns = self.requirements.patterns();

        if patterns.is_empty() {
            return;
        }

        code.write_block(format!("file static class {PATTERNS}"), |code| {
            for (index, source) in patterns.iter().enumerate() {
                let table =
                    PatternTable::compile(source).expect("the constraints compile patterns");

                code.write_line(format!(
                    "public static readonly global::Typedef.Core.Validation.Pattern P{index} = global::Typedef.Core.Validation.Pattern.Decode(\"{}\");",
                    PatternTableEncoding::new(&table).to_base64()
                ));
            }
        });
    }

    pub fn find_pattern_table(&self, source: &str) -> String {
        let index = self
            .requirements
            .find_pattern_index(source)
            .expect("the requirements list every pattern");

        format!("{PATTERNS}.P{index}")
    }

    /// The length bounds and the pattern, or `null`, of a string.
    pub fn create_string_arguments(&self, requirements: &StringRequirementContainer) -> String {
        let pattern = requirements.pattern.as_deref().map_or_else(
            || "null".to_owned(),
            |pattern| self.find_pattern_table(pattern),
        );

        format!(
            "{}, {pattern}",
            Self::create_length_arguments(requirements.length)
        )
    }

    pub fn create_length_arguments(length: Length) -> String {
        let max = length
            .max
            .map_or_else(|| "long.MaxValue".to_owned(), |max| format!("{max}L"));

        format!("{}L, {max}", length.min)
    }

    /// The minimum and maximum of `shape` as arguments of the `ValidateRange` overload for `kind`, or `None` when it
    /// has no bounds.
    pub fn resolve_bounds(kind: NumberKind, shape: &TypeShape<'_>) -> Option<(String, String)> {
        let TypeShape::Number(_, bounds) = shape else {
            return None;
        };

        if bounds.is_any() {
            return None;
        }

        let (min, max) =
            Schema::resolve_bounds(kind, bounds).expect("the constraints verify bounds");
        let csharp = kind.to_cs_type();
        let bound = |value: Option<Value>, end: &str| match (value, Self::map_range_type(kind)) {
            (Some(Value::Integer(value)), "ulong") => format!("{value}ul"),
            (Some(Value::Integer(value)), "long") => format!("{value}L"),
            (Some(Value::Integer(value)), _) => format!("{value}d"),
            (Some(Value::Float(value)), _) => value.to_cs_literal(),
            (_, "double") => format!(
                "double.{}Infinity",
                if end == "Min" { "Negative" } else { "Positive" }
            ),
            (_, range) => format!("({range}){csharp}.{end}Value"),
        };

        Some((bound(min, "Min"), bound(max, "Max")))
    }

    /// The parameter type of the `ValidateRange` overload for `kind`.
    pub fn map_range_type(kind: NumberKind) -> &'static str {
        match kind {
            NumberKind::U64 | NumberKind::Fixed64 => "ulong",
            NumberKind::F32 | NumberKind::F64 => "double",
            _ => "long",
        }
    }
}
