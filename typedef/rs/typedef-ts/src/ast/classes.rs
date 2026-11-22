use oxc_allocator::ArenaBox;
use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, ClassElement, Expression, FormalParameter,
    FormalParameterKind, FormalParameters, Function, FunctionBody, FunctionType,
    MethodDefinitionKind, MethodDefinitionType, PropertyDefinitionType, PropertyKey, Statement,
    TSAccessibility, TSType, TSTypeParameter, TSTypeParameterDeclaration,
};
use oxc_span::{SPAN, Span};

use super::Ts;

const CONSTRUCTOR: &str = "constructor";

/// Type parameter `name extends constraint`.
pub struct TypeParameter<'a> {
    pub name: &'static str,
    pub constraint: TSType<'a>,
}

pub struct Parameter<'a> {
    pub name: &'static str,
    pub ty: TSType<'a>,
    pub optional: bool,
}

impl<'a> Parameter<'a> {
    pub fn new(name: &'static str, ty: TSType<'a>) -> Self {
        Self {
            name,
            ty,
            optional: false,
        }
    }

    pub fn optional(name: &'static str, ty: TSType<'a>) -> Self {
        Self {
            name,
            ty,
            optional: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each bool is one TypeScript modifier a member may carry alongside the others"
)]
pub struct ModifierContainer {
    pub is_static: bool,
    pub readonly: bool,
    pub protected: bool,
    pub is_override: bool,
    /// A property declared for its type only, which a base class stores.
    pub is_declared: bool,
}

impl ModifierContainer {
    pub const NONE: Self = Self {
        is_static: false,
        readonly: false,
        protected: false,
        is_override: false,
        is_declared: false,
    };
    pub const OVERRIDE: Self = Self {
        is_override: true,
        ..Self::NONE
    };
    pub const PROTECTED_DECLARED_READONLY: Self = Self {
        is_declared: true,
        ..Self::PROTECTED_READONLY
    };
    pub const PROTECTED_READONLY: Self = Self {
        protected: true,
        readonly: true,
        ..Self::NONE
    };
    pub const STATIC: Self = Self {
        is_static: true,
        ..Self::NONE
    };
    pub const STATIC_READONLY: Self = Self {
        is_static: true,
        readonly: true,
        ..Self::NONE
    };

    #[must_use]
    pub fn with_override(self, is_override: bool) -> Self {
        Self {
            is_override,
            ..self
        }
    }

    fn accessibility(self) -> Option<TSAccessibility> {
        self.protected.then_some(TSAccessibility::Protected)
    }
}

impl<'a> Ts<'a> {
    fn create_key(&self, name: &str) -> PropertyKey<'a> {
        PropertyKey::new_static_identifier(SPAN, self.allocate_text(name), self)
    }

    fn create_parameters(
        &self,
        parameters: Vec<Parameter<'a>>,
    ) -> ArenaBox<'a, FormalParameters<'a>> {
        let items = parameters.into_iter().map(|parameter| {
            FormalParameter::new(
                SPAN,
                self.allocate_vec([]),
                BindingPattern::new_binding_identifier(
                    SPAN,
                    self.allocate_text(parameter.name),
                    self,
                ),
                Some(self.create_annotation(parameter.ty)),
                None,
                parameter.optional,
                None,
                false,
                false,
                self,
            )
        });

        FormalParameters::boxed(
            SPAN,
            FormalParameterKind::FormalParameter,
            self.allocate_vec(items),
            None,
            self,
        )
    }

    fn create_type_parameters(
        &self,
        type_parameters: Vec<TypeParameter<'a>>,
    ) -> Option<ArenaBox<'a, TSTypeParameterDeclaration<'a>>> {
        if type_parameters.is_empty() {
            return None;
        }

        let items = type_parameters.into_iter().map(|parameter| {
            TSTypeParameter::new(
                SPAN,
                BindingIdentifier::new(SPAN, self.allocate_text(parameter.name), self),
                Some(parameter.constraint),
                None,
                false,
                false,
                false,
                self,
            )
        });

        Some(TSTypeParameterDeclaration::boxed(
            SPAN,
            self.allocate_vec(items),
            self,
        ))
    }

    pub fn create_function(
        &self,
        kind: FunctionType,
        name: Option<&str>,
        type_parameters: Vec<TypeParameter<'a>>,
        parameters: Vec<Parameter<'a>>,
        returns: Option<TSType<'a>>,
        body: Option<Vec<Statement<'a>>>,
    ) -> ArenaBox<'a, Function<'a>> {
        Function::boxed(
            SPAN,
            kind,
            name.map(|name| BindingIdentifier::new(SPAN, self.allocate_text(name), self)),
            false,
            false,
            false,
            self.create_type_parameters(type_parameters),
            None,
            self.create_parameters(parameters),
            returns.map(|returns| self.create_annotation(returns)),
            body.map(|body| {
                FunctionBody::boxed(SPAN, self.allocate_vec([]), self.allocate_vec(body), self)
            }),
            self,
        )
    }

    pub fn create_property(
        &self,
        span: Span,
        name: &str,
        ty: Option<TSType<'a>>,
        value: Option<Expression<'a>>,
        modifiers: ModifierContainer,
    ) -> ClassElement<'a> {
        ClassElement::new_property_definition(
            span,
            PropertyDefinitionType::PropertyDefinition,
            self.allocate_vec([]),
            self.create_key(name),
            ty.map(|ty| self.create_annotation(ty)),
            value,
            false,
            modifiers.is_static,
            false,
            modifiers.is_override,
            false,
            false,
            modifiers.readonly,
            modifiers.accessibility(),
            self,
        )
    }

    /// Creates computed class property `[key]: ty`.
    pub fn create_computed_property(
        &self,
        key: Expression<'a>,
        ty: TSType<'a>,
        modifiers: ModifierContainer,
    ) -> ClassElement<'a> {
        ClassElement::new_property_definition(
            SPAN,
            PropertyDefinitionType::PropertyDefinition,
            self.allocate_vec([]),
            PropertyKey::from(key),
            Some(self.create_annotation(ty)),
            None,
            true,
            modifiers.is_static,
            modifiers.is_declared,
            modifiers.is_override,
            false,
            false,
            modifiers.readonly,
            modifiers.accessibility(),
            self,
        )
    }

    pub fn create_constructor(
        &self,
        parameters: Vec<Parameter<'a>>,
        body: Vec<Statement<'a>>,
    ) -> ClassElement<'a> {
        self.create_method_definition(
            SPAN,
            CONSTRUCTOR,
            MethodDefinitionKind::Constructor,
            Vec::new(),
            parameters,
            None,
            Some(body),
            ModifierContainer::NONE,
        )
    }

    pub fn create_method(
        &self,
        span: Span,
        name: &str,
        parameters: Vec<Parameter<'a>>,
        returns: TSType<'a>,
        body: Vec<Statement<'a>>,
        modifiers: ModifierContainer,
    ) -> ClassElement<'a> {
        self.create_method_definition(
            span,
            name,
            MethodDefinitionKind::Method,
            Vec::new(),
            parameters,
            Some(returns),
            Some(body),
            modifiers,
        )
    }

    /// Creates a method with generic `type_parameters`.
    pub fn create_generic_method(
        &self,
        name: &str,
        type_parameters: Vec<TypeParameter<'a>>,
        parameters: Vec<Parameter<'a>>,
        returns: TSType<'a>,
        body: Vec<Statement<'a>>,
        modifiers: ModifierContainer,
    ) -> ClassElement<'a> {
        self.create_method_definition(
            SPAN,
            name,
            MethodDefinitionKind::Method,
            type_parameters,
            parameters,
            Some(returns),
            Some(body),
            modifiers,
        )
    }

    pub fn create_abstract_method(
        &self,
        name: &str,
        parameters: Vec<Parameter<'a>>,
        returns: TSType<'a>,
    ) -> ClassElement<'a> {
        self.create_method_definition(
            SPAN,
            name,
            MethodDefinitionKind::Method,
            Vec::new(),
            parameters,
            Some(returns),
            None,
            ModifierContainer::NONE,
        )
    }

    pub fn create_getter(
        &self,
        span: Span,
        name: &str,
        returns: TSType<'a>,
        body: Vec<Statement<'a>>,
    ) -> ClassElement<'a> {
        self.create_method_definition(
            span,
            name,
            MethodDefinitionKind::Get,
            Vec::new(),
            Vec::new(),
            Some(returns),
            Some(body),
            ModifierContainer::NONE,
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the parts of a method definition"
    )]
    fn create_method_definition(
        &self,
        span: Span,
        name: &str,
        kind: MethodDefinitionKind,
        type_parameters: Vec<TypeParameter<'a>>,
        parameters: Vec<Parameter<'a>>,
        returns: Option<TSType<'a>>,
        body: Option<Vec<Statement<'a>>>,
        modifiers: ModifierContainer,
    ) -> ClassElement<'a> {
        let (definition, function) = if body.is_some() {
            (
                MethodDefinitionType::MethodDefinition,
                FunctionType::FunctionExpression,
            )
        } else {
            (
                MethodDefinitionType::TSAbstractMethodDefinition,
                FunctionType::TSEmptyBodyFunctionExpression,
            )
        };

        ClassElement::new_method_definition(
            span,
            definition,
            self.allocate_vec([]),
            self.create_key(name),
            self.create_function(function, None, type_parameters, parameters, returns, body),
            kind,
            false,
            modifiers.is_static,
            modifiers.is_override,
            false,
            modifiers.accessibility(),
            self,
        )
    }
}
