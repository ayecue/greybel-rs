pub mod ts;

use oxc_allocator::Allocator;
use oxc_ast::ast::{ClassElement, Statement};
use oxc_span::SPAN;
use typedef_schema::{Schema, TypeDeclaration, Variant};
use typedef_ts::{ModifierContainer, Ts, TsCodec, TsDeclarationBuilder, TsTypeMapper};

pub const SETTINGS: &str = r#"
/// Message severity.
enum Level {
    Warning,
    Error,
}

const MAX_CHARS: u32 = 160000;

/// Settings of a tool.
struct Settings {
    name: string = "tool",
    max_chars: u32 = MAX_CHARS,
    level?: Level,
}

union Output {
    Text(string),
    File { path: string },
    Nothing,
}
"#;

/// A codec that adds a static `codec` property to classes and a `codec` constant to enumeration namespaces.
pub struct MarkerCodec<'t, 'a> {
    pub ts: &'t Ts<'a>,
}

impl<'a> MarkerCodec<'_, 'a> {
    fn generate_marker(&self, name: &str) -> ClassElement<'a> {
        let ts = self.ts;

        ts.create_property(
            SPAN,
            "codec",
            None,
            Some(ts.create_string_literal(name)),
            ModifierContainer::STATIC_READONLY,
        )
    }
}

impl<'a> TsCodec<'a> for MarkerCodec<'_, 'a> {
    fn generate_struct_members(&self, declaration: &TypeDeclaration) -> Vec<ClassElement<'a>> {
        vec![self.generate_marker(&declaration.name)]
    }

    fn generate_union_members(&self, declaration: &TypeDeclaration) -> Vec<ClassElement<'a>> {
        vec![self.generate_marker(&declaration.name)]
    }

    fn generate_variant_members(
        &self,
        _: &TypeDeclaration,
        variant: &Variant,
    ) -> Vec<ClassElement<'a>> {
        vec![self.generate_marker(&variant.name)]
    }

    fn generate_enumeration_functions(&self, declaration: &TypeDeclaration) -> Vec<Statement<'a>> {
        let ts = self.ts;

        vec![ts.create_exported_const(SPAN, "codec", ts.create_string_literal(&declaration.name))]
    }
}

/// The TypeScript `TsDeclarationBuilder` prints for `source`, with `MarkerCodec`.
pub fn declare(source: &str) -> String {
    let schema = Schema::parse(source).unwrap();
    let allocator = Allocator::default();
    let ts = Ts::new(&allocator);
    let types = TsTypeMapper::new(&ts);
    let codec = MarkerCodec { ts: &ts };
    let declarations = TsDeclarationBuilder::new(&types, &schema)
        .with_codec(&codec)
        .generate_declarations();

    ts.print(declarations)
}

/// The byte position of `needle` in `text`; fails the test when `text` lacks it.
pub fn find_position(text: &str, needle: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("the generated code contains `{needle}`:\n{text}"))
}
