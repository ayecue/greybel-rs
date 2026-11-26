use oxc_ast::ast::{BinaryOperator, ClassElement, Expression, Statement};
use typedef_schema::{Field, Schema, TypeDeclaration, TypeShape};

use super::{BODY_KEY, BODY_PARAMETER, FIELDS_INTERFACE, INIT_INTERFACE};
use crate::ast::{InterfaceProperty, ModifierContainer, Parameter, Ts};
use crate::type_mapper::TsTypeMapper;
use crate::type_mapper::names::TsName;

/// The members a class of fields declares: the `Fields` and `Init` interfaces, the constructor that stores them with
/// their defaults, and a getter for each. A class extending another declares only its own fields' getters and stores
/// its fields through the base class's constructor.
pub struct TsFieldMemberBuilder<'r, 't, 'a> {
    ts: &'t Ts<'a>,
    types: &'r TsTypeMapper<'t, 'a>,
    schema: &'t Schema,
    /// The base class's properties, then the class's own.
    properties: Vec<&'t Field>,
    /// The class's own `flatten` fields, whose struct a getter creates from the class's properties.
    flatten_fields: Vec<&'t Field>,
    own_start: usize,
    parent: Option<String>,
    class: String,
}

impl<'r, 't, 'a> TsFieldMemberBuilder<'r, 't, 'a> {
    /// The members of `class`, which has `fields` with flattened fields replaced by theirs.
    #[must_use]
    pub fn new(
        types: &'r TsTypeMapper<'t, 'a>,
        schema: &'t Schema,
        fields: &'t [Field],
        class: String,
    ) -> Self {
        Self {
            ts: types.ts(),
            types,
            schema,
            properties: schema.flatten_fields(fields),
            flatten_fields: fields.iter().filter(|field| field.flatten).collect(),
            own_start: 0,
            parent: None,
            class,
        }
    }

    /// The members of the class when it extends the class of struct `parent`.
    #[must_use]
    pub fn with_parent(mut self, parent: &'t TypeDeclaration) -> Self {
        let mut properties = self.schema.resolve_struct_properties(parent);

        self.own_start = properties.len();
        properties.append(&mut self.properties);
        self.properties = properties;
        self.parent = Some(parent.name.clone());

        self
    }

    /// The base class's properties, then the class's own.
    #[must_use]
    pub fn properties(&self) -> &[&'t Field] {
        &self.properties
    }

    fn own_properties(&self) -> &[&'t Field] {
        &self.properties[self.own_start..]
    }

    fn inherited_properties(&self) -> &[&'t Field] {
        &self.properties[..self.own_start]
    }

    #[must_use]
    pub fn has_properties(&self) -> bool {
        !self.properties.is_empty()
    }

    #[must_use]
    pub fn format_fields_type(&self) -> String {
        format!("{}.{FIELDS_INTERFACE}", self.class)
    }

    /// The type the constructor takes: `Init` when a field has a default, else `Fields`.
    #[must_use]
    pub fn format_init_type(&self) -> String {
        let interface = if self.has_defaults() {
            INIT_INTERFACE
        } else {
            FIELDS_INTERFACE
        };

        format!("{}.{interface}", self.class)
    }

    fn has_defaults(&self) -> bool {
        self.has_defaults_in(&self.properties)
    }

    fn has_defaults_in(&self, properties: &[&Field]) -> bool {
        properties
            .iter()
            .any(|field| self.schema.resolve_default(field).is_some())
    }

    /// The `Fields` or `Init` interface of the base class that the class's own interface extends.
    fn format_inherited_interface(&self, init: bool) -> Option<String> {
        let parent = self.parent.as_ref()?;
        let inherited = self.inherited_properties();

        if inherited.is_empty() {
            return None;
        }

        let interface = if init && self.has_defaults_in(inherited) {
            INIT_INTERFACE
        } else {
            FIELDS_INTERFACE
        };

        Some(format!("{parent}.{interface}"))
    }

    /// The `[BODY]` property and the constructor, which calls `super()` first in a variant or a class extending another.
    /// A class extending a class of fields passes them to its constructor and adds the defaults of its own fields.
    #[must_use]
    pub fn generate_body(&self, variant: bool) -> Vec<ClassElement<'a>> {
        let ts = self.ts;

        if !self.has_properties() {
            return Vec::new();
        }

        let body = || ts.create_index(ts.create_this(), ts.create_id(BODY_KEY));
        let inherits_body = !self.inherited_properties().is_empty();
        let mut statements = Vec::new();

        if inherits_body {
            statements.push(ts.create_expression_statement(
                ts.create_call(ts.create_super(), vec![ts.create_id(BODY_PARAMETER)]),
            ));
            if self.has_defaults_in(self.own_properties()) {
                statements.push(ts.create_expression_statement(ts.create_assignment(
                    body(),
                    self.generate_defaults(body(), self.own_properties()),
                )));
            }
        } else {
            if variant || self.parent.is_some() {
                statements.push(
                    ts.create_expression_statement(ts.create_call(ts.create_super(), Vec::new())),
                );
            }

            statements.push(ts.create_expression_statement(ts.create_assignment(
                body(),
                self.generate_defaults(ts.create_id(BODY_PARAMETER), &self.properties),
            )));
        }

        let modifiers = if inherits_body {
            ModifierContainer::PROTECTED_DECLARED_READONLY
        } else {
            ModifierContainer::PROTECTED_READONLY
        };

        vec![
            ts.create_computed_property(
                ts.create_id(BODY_KEY),
                ts.create_type(&self.format_fields_type(), Vec::new()),
                modifiers,
            ),
            ts.create_constructor(
                vec![Parameter::new(
                    BODY_PARAMETER,
                    ts.create_type(&self.format_init_type(), Vec::new()),
                )],
                statements,
            ),
        ]
    }

    /// A getter for each of the class's own fields, and for each of its `flatten` fields one that creates the field's
    /// struct from the class's properties.
    #[must_use]
    pub fn generate_getters(&self) -> Vec<ClassElement<'a>> {
        let ts = self.ts;
        let flatten_getters = self.flatten_fields.iter().filter_map(|field| {
            let TypeShape::Struct(name) = self.schema.resolve_shape(&field.ty) else {
                return None;
            };
            let structure = self.schema.find_declaration(name)?;
            let properties: Vec<String> = self
                .schema
                .resolve_struct_properties(structure)
                .iter()
                .map(|property| property.name.to_property_name())
                .collect();
            let values = properties
                .iter()
                .map(|property| {
                    (
                        property.as_str(),
                        ts.create_member(
                            ts.create_index(ts.create_this(), ts.create_id(BODY_KEY)),
                            property,
                        ),
                    )
                })
                .collect();
            let class = self.types.map_declared_name(name);

            Some(
                ts.create_getter(
                    ts.attach_docs(&field.docs),
                    &field.name.to_property_name(),
                    self.types
                        .map_field_type(field, &self.schema.resolve_shape(&field.ty)),
                    vec![ts.create_return(Some(
                        ts.create_new(ts.create_path(&class), vec![ts.create_object(values)]),
                    ))],
                ),
            )
        });

        self.own_properties()
            .iter()
            .map(|field| {
                let property = field.name.to_property_name();

                ts.create_getter(
                    ts.attach_docs(&field.docs),
                    &property,
                    self.types
                        .map_field_type(field, &self.schema.resolve_shape(&field.ty)),
                    vec![ts.create_return(Some(ts.create_member(
                        ts.create_index(ts.create_this(), ts.create_id(BODY_KEY)),
                        &property,
                    )))],
                )
            })
            .chain(flatten_getters)
            .collect()
    }

    /// `source` with the defaults of `properties` absent from the constructor's argument:
    /// `{ ...source, field: body.field ?? default }`.
    fn generate_defaults(&self, source: Expression<'a>, properties: &[&Field]) -> Expression<'a> {
        let ts = self.ts;
        let schema = self.schema;

        if !self.has_defaults_in(properties) {
            return source;
        }

        let defaults: Vec<_> = properties
            .iter()
            .filter_map(|field| {
                Some((
                    field.name.to_property_name(),
                    schema.resolve_shape(&field.ty),
                    schema.resolve_default(field)?,
                ))
            })
            .collect();
        let properties = defaults
            .iter()
            .map(|(property, shape, default)| {
                let body_access = || ts.create_member(ts.create_id(BODY_PARAMETER), property);
                let default = self.types.map_value(default, shape);
                let value = if matches!(shape, TypeShape::Nullable(_)) {
                    let absent = ts.create_binary(
                        body_access(),
                        BinaryOperator::StrictEquality,
                        ts.create_undefined_literal(),
                    );

                    ts.create_conditional(absent, default, body_access())
                } else {
                    ts.create_coalesce(body_access(), default)
                };

                (property.as_str(), value)
            })
            .collect();

        ts.create_spread(source, properties)
    }

    /// The `Fields` interface, and `Init` with the defaulted fields optional when a field has a default.
    #[must_use]
    pub fn generate_interfaces(&self) -> Vec<Statement<'a>> {
        if !self.has_properties() {
            return Vec::new();
        }

        let mut interfaces = vec![self.generate_interface(FIELDS_INTERFACE, false)];

        if self.has_defaults() {
            interfaces.push(self.generate_interface(INIT_INTERFACE, true));
        }

        interfaces
    }

    /// The interface of the class's own fields, extending the base class's.
    fn generate_interface(&self, name: &str, defaults_optional: bool) -> Statement<'a> {
        let schema = self.schema;
        let base = self.format_inherited_interface(defaults_optional);
        let properties = if base.is_some() {
            self.own_properties()
        } else {
            &self.properties
        };
        let properties = properties
            .iter()
            .map(|field| InterfaceProperty {
                name: field.name.to_property_name(),
                optional: field.optional
                    || (defaults_optional && schema.resolve_default(field).is_some()),
                ty: self.types.map_type(&schema.resolve_shape(&field.ty)),
            })
            .collect();

        self.ts
            .create_interface_extension(name, base.as_deref(), properties)
    }
}
