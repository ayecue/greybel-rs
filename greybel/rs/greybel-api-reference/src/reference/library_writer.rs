use greybel_type_analyzer::{FunctionDoc, PropertyDoc, TypeDefinition, TypeDefinitionBody};

use super::section_writer::SectionWriter;
use crate::code_highlighter::CodeHighlighter;
use crate::library::{LibraryFunction, LibraryModule, LibraryPage};
use crate::protocol::{Argument, Block, Member, MemberKind, Section, TypeText};

pub(super) struct LibraryWriter<'a> {
    sections: &'a SectionWriter<'a>,
    highlighter: &'a CodeHighlighter,
}

impl<'a> LibraryWriter<'a> {
    pub(super) const fn new(
        sections: &'a SectionWriter<'a>,
        highlighter: &'a CodeHighlighter,
    ) -> Self {
        Self {
            sections,
            highlighter,
        }
    }

    pub(super) fn write(&self, pages: &[LibraryPage<'_>]) -> Vec<Section> {
        pages
            .iter()
            .map(|page| match page {
                LibraryPage::Module(module) => self.write_module(module),
                LibraryPage::Type { definition, .. } => self.write_type(definition),
                LibraryPage::Class { signature, .. } => self.sections.write_section(signature),
            })
            .collect()
    }

    fn write_module(&self, module: &LibraryModule) -> Section {
        Section {
            name: module.name.clone(),
            extends: None,
            description: self.parse_blocks(module.description.as_deref()),
            example: module
                .binding
                .as_ref()
                .map(|binding| {
                    let import = format!("#import {binding} from \"{}\"", module.name);

                    if module.examples.is_empty() {
                        self.highlighter.highlight_code(&import)
                    } else {
                        self.highlighter.highlight_code(&module.examples.join("\n"))
                    }
                })
                .unwrap_or_default(),
            members: module
                .functions
                .iter()
                .map(|function| self.write_function(function))
                .collect(),
            alias: None,
            binding: module.binding.clone(),
            exports: module.exports.clone(),
        }
    }

    fn write_function(&self, function: &LibraryFunction) -> Member {
        Member {
            name: function.name.clone(),
            tags: Vec::new(),
            kind: MemberKind::Function {
                arguments: function.arguments.clone(),
                returns: function.returns.clone(),
                return_variations: Vec::new(),
            },
            description: self.parse_blocks(function.description.as_deref()),
            example: if function.examples.is_empty() {
                Vec::new()
            } else {
                self.highlighter
                    .highlight_code(&function.examples.join("\n"))
            },
        }
    }

    fn write_type(&self, definition: &TypeDefinition) -> Section {
        let (extends, alias, mut members) = match &definition.body {
            TypeDefinitionBody::Alias(expr) => {
                (None, Some(TypeText::from_type_expr(expr)), Vec::new())
            }
            TypeDefinitionBody::Members(doc) => (
                doc.extends.as_ref().map(ToString::to_string),
                None,
                doc.properties
                    .iter()
                    .map(|property| self.write_property(property))
                    .chain(
                        doc.functions
                            .iter()
                            .map(|function| self.write_method(function)),
                    )
                    .collect(),
            ),
        };

        members.sort_by(|a: &Member, b| a.name.cmp(&b.name));

        Section {
            name: definition.name.clone(),
            extends,
            description: self.parse_blocks(definition.description.as_deref()),
            example: Vec::new(),
            members,
            alias,
            binding: None,
            exports: Vec::new(),
        }
    }

    fn write_property(&self, property: &PropertyDoc) -> Member {
        Member {
            name: property.path.join("."),
            tags: Vec::new(),
            kind: MemberKind::Value {
                r#type: TypeText::from_type_expr(&property.ty),
            },
            description: self.parse_blocks(property.description.as_deref()),
            example: Vec::new(),
        }
    }

    fn write_method(&self, function: &FunctionDoc) -> Member {
        Member {
            name: function.name.clone(),
            tags: Vec::new(),
            kind: MemberKind::Function {
                arguments: function
                    .params
                    .iter()
                    .map(|param| Argument {
                        name: param.name.clone(),
                        optional: param.optional,
                        types: param
                            .ty
                            .as_ref()
                            .map(TypeText::from_alternatives)
                            .unwrap_or_default(),
                        default: None,
                    })
                    .collect(),
                returns: function
                    .returns
                    .as_ref()
                    .map(TypeText::from_alternatives)
                    .unwrap_or_default(),
                return_variations: Vec::new(),
            },
            description: self.parse_blocks(function.description.as_deref()),
            example: if function.examples.is_empty() {
                Vec::new()
            } else {
                self.highlighter
                    .highlight_code(&function.examples.join("\n"))
            },
        }
    }

    fn parse_blocks(&self, text: Option<&str>) -> Vec<Block> {
        text.map(|text| self.sections.parse_blocks(text))
            .unwrap_or_default()
    }
}
