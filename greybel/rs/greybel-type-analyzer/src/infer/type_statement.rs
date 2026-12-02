use greybel_core::syntax::greybel::{TypeBody, TypeMember};
use greybel_core::{Ast, NodeKind, Span};

use super::Inference;
use crate::annotation::{
    AliasDoc, CommentTable, FunctionDoc, ParamDoc, PropertyDoc, TextPosition, TypeDoc, TypeExpr,
};
use crate::model::{DocumentIndex, TypeDefinition, TypeDefinitionBody};
use crate::types::TypeId;

#[derive(Debug, Clone)]
pub(super) struct TypeAlias {
    parameters: Vec<String>,
    ty: TypeExpr,
}

impl Inference<'_> {
    pub(super) fn type_statement_docs(&mut self, document: usize) -> Vec<(Span, TypeDoc)> {
        let ast = self.documents[document].ast;
        let comments = self.documents[document].comments;
        let index = DocumentIndex::try_from(document).expect("value fits the target integer type");
        let mut docs = Vec::new();
        let comment_aliases: Vec<AliasDoc> = self.documents[document]
            .comments
            .blocks
            .iter()
            .flat_map(|block| block.doc.aliases.iter().cloned())
            .collect();

        for alias in comment_aliases {
            self.type_aliases.insert(
                alias.name,
                TypeAlias {
                    parameters: alias.type_parameters,
                    ty: alias.ty,
                },
            );
        }

        for &node in ast.type_syntax.declarations() {
            let NodeKind::TypeStatement(statement) = ast.kind(node) else {
                continue;
            };
            let name = ast.slice(statement.name).to_owned();
            let parameters = statement
                .type_parameters
                .iter()
                .map(|&parameter| ast.slice(parameter).to_owned())
                .collect();
            let description = Self::describe_line(ast, comments, ast.span(node));

            match &statement.body {
                TypeBody::Alias(ty) => {
                    if let Some(ty) = TypeExpr::parse(ast.slice(*ty)) {
                        self.model.add_type_definition(TypeDefinition {
                            name: name.clone(),
                            document: index,
                            description,
                            body: TypeDefinitionBody::Alias(ty.clone()),
                        });
                        self.type_aliases.insert(name, TypeAlias { parameters, ty });
                    }
                }
                TypeBody::Members { base, members } => {
                    let mut doc = Self::type_doc(ast, comments, name, parameters, *base, members);

                    doc.description = description;
                    self.model.add_type_definition(TypeDefinition {
                        name: doc.name.clone(),
                        document: index,
                        description: doc.description.clone(),
                        body: TypeDefinitionBody::Members(doc.clone()),
                    });
                    docs.push((ast.span(node), doc));
                }
            }
        }

        docs
    }

    /// The description of the doc comment right above the code at `span`.
    fn describe_line(ast: &Ast, comments: &CommentTable, span: Span) -> Option<String> {
        comments
            .doc_at(ast.lines().line(span.start))
            .and_then(|doc| doc.description.clone())
    }

    fn type_doc(
        ast: &Ast,
        comments: &CommentTable,
        name: String,
        type_parameters: Vec<String>,
        extends: Option<Span>,
        members: &[TypeMember],
    ) -> TypeDoc {
        let parse = |span: Option<Span>| span.and_then(|span| TypeExpr::parse(ast.slice(span)));
        let mut doc = TypeDoc {
            name,
            line: 0,
            virtual_type: true,
            type_parameters,
            extends: parse(extends),
            properties: Vec::new(),
            functions: Vec::new(),
            description: None,
        };

        for member in members {
            let member_name = ast.slice(member.name).to_owned();
            let description = Self::describe_line(ast, comments, member.name);

            match &member.parameters {
                Some(parameters) => doc.functions.push(FunctionDoc {
                    line: 0,
                    name: member_name,
                    params: parameters
                        .iter()
                        .map(|parameter| ParamDoc {
                            name: ast.slice(parameter.name).to_owned(),
                            name_position: TextPosition::default(),
                            ty: parse(parameter.ty),
                            description: None,
                            optional: parameter.optional,
                        })
                        .collect(),
                    returns: parse(member.ty),
                    mutated_parameter: None,
                    description,
                    examples: Vec::new(),
                }),
                None => {
                    if let Some(ty) = parse(member.ty) {
                        doc.properties.push(PropertyDoc {
                            line: 0,
                            path: vec![member_name],
                            ty,
                            description,
                            optional: member.optional,
                            readonly: member.readonly,
                        });
                    }
                }
            }
        }

        doc
    }

    pub(super) fn alias_type(&mut self, name: &str, arguments: &[TypeId]) -> Option<TypeId> {
        let alias = self.type_aliases.get(name)?.clone();

        if self.resolving_aliases.iter().any(|alias| alias == name) {
            return Some(TypeId::UNKNOWN);
        }

        let depth = self.type_parameters_in_scope.len();

        for (index, parameter) in alias.parameters.iter().enumerate() {
            let argument = arguments.get(index).copied().unwrap_or(TypeId::ANY);

            self.type_parameters_in_scope
                .push((parameter.clone(), argument));
        }

        self.resolving_aliases.push(name.to_owned());

        let ty = self.resolve_type(&alias.ty);

        self.resolving_aliases.pop();
        self.type_parameters_in_scope.truncate(depth);

        Some(ty)
    }
}
