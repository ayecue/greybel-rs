use std::borrow::Cow;

use greybel_core::{BinaryOp, LiteralValue, NodeId, NodeKind};
use greybel_symbols::names::{GLOBALS, LOCALS, OUTER};
use rustc_hash::{FxHashMap, FxHashSet};

use super::Inference;
use crate::model::{DocumentIndex, KeyRef, NameId, ScopeId, Site};

type ConstantVariable = (ScopeId, NameId);

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ConstantKey<'a> {
    String(Cow<'a, str>),
    Number(KeyRef<'static>),
}

impl<'a> ConstantKey<'a> {
    pub(crate) fn as_key_ref(&self) -> KeyRef<'_> {
        match self {
            Self::String(text) => KeyRef::String(text),
            Self::Number(key) => *key,
        }
    }

    fn concat(left: Self, right: Self) -> Option<Self> {
        match (left, right) {
            (Self::String(mut left), Self::String(right)) => {
                left.to_mut().push_str(&right);

                Some(Self::String(left))
            }
            (Self::String(mut left), Self::Number(right)) => {
                left.to_mut()
                    .push_str(&Self::integer_text(Self::key_number(right))?);

                Some(Self::String(left))
            }
            (Self::Number(left), Self::String(right)) => Some(Self::String(Cow::Owned(format!(
                "{}{}",
                Self::integer_text(Self::key_number(left))?,
                right
            )))),
            (Self::Number(left), Self::Number(right)) => Some(Self::Number(KeyRef::from_number(
                Self::key_number(left) + Self::key_number(right),
            ))),
        }
    }

    fn key_number(key: KeyRef<'static>) -> f64 {
        match key {
            KeyRef::Number(bits) => f64::from_bits(bits),
            KeyRef::String(_) => unreachable!("number keys contain numeric bits"),
        }
    }

    fn integer_text(value: f64) -> Option<String> {
        if !value.is_finite() || value.fract() != 0.0 {
            return None;
        }

        if value.abs() < 1e15 {
            #[expect(clippy::cast_possible_truncation, reason = "the value is an integer")]
            return Some((value as i64).to_string());
        }

        Some(format!("{value:.0}"))
    }
}

#[derive(Debug, Default)]
pub(crate) struct ConstantTable {
    writes: FxHashMap<ConstantVariable, ConstantWrite>,
    dynamic_scopes: FxHashSet<ScopeId>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ConstantWrite {
    count: usize,
    init: Option<Site>,
}

#[derive(Debug, Clone, Copy)]
struct AliasSource {
    variable: ConstantVariable,
    init: Site,
    scope: ScopeId,
}

#[derive(Debug, Clone, Copy)]
enum ScopeKey {
    Name(NameId),
    Expression(Site),
}

#[derive(Debug, Clone, Copy)]
struct ScopeWrite {
    base: Site,
    scope: ScopeId,
    key: ScopeKey,
    init: Option<Site>,
}

type ConstantSourceTable = (
    FxHashMap<ConstantVariable, ConstantWrite>,
    Vec<AliasSource>,
    Vec<ScopeWrite>,
);

impl<'a> Inference<'a> {
    pub(super) fn declare_constants(&mut self, documents: FxHashSet<DocumentIndex>) {
        let (writes, aliases, scope_writes) = self.collect_constant_sources(documents);

        self.resolve_constants(&writes, &aliases, &scope_writes);
        self.current_document = 0;
    }

    fn collect_constant_sources(
        &mut self,
        documents: FxHashSet<DocumentIndex>,
    ) -> ConstantSourceTable {
        let mut direct_writes = FxHashMap::default();
        let mut alias_sources = Vec::new();
        let mut scope_writes = Vec::new();
        let mut parameters = FxHashSet::default();

        for document in documents {
            self.current_document = document;

            let ast = self.ast();
            let nodes: Vec<_> = ast.descendants(ast.root()).collect();

            for &node in &nodes {
                let NodeKind::Function(function) = ast.kind(node) else {
                    continue;
                };
                let scope = ScopeId::Function(
                    self.model
                        .function_at(self.site(node))
                        .expect("declared function scope"),
                );

                for &parameter in ast.list(function.parameters) {
                    let variable = match ast.kind(parameter) {
                        NodeKind::Assignment(assignment) => {
                            parameters.insert(self.site(parameter));

                            assignment.variable
                        }
                        _ => parameter,
                    };
                    let Some(name) = self.identifier_name_id(variable) else {
                        continue;
                    };

                    ConstantTable::add_write(&mut direct_writes, (scope, name), None);
                }
            }

            for node in nodes {
                let scope = self.constant_scope(self.site(node));

                match ast.kind(node) {
                    NodeKind::Assignment(assignment) if !parameters.contains(&self.site(node)) => {
                        let init = (!assignment.shorthand).then_some(assignment.init);

                        if let Some(name) = self.identifier_name_id(assignment.variable) {
                            let variable = (scope, name);

                            ConstantTable::add_write(
                                &mut direct_writes,
                                variable,
                                init.map(|node| self.site(node)),
                            );
                            alias_sources.push(AliasSource {
                                variable,
                                init: self.site(assignment.init),
                                scope,
                            });
                        } else {
                            self.collect_scope_write(
                                assignment.variable,
                                scope,
                                init.map(|node| self.site(node)),
                                &mut scope_writes,
                            );
                        }
                    }
                    NodeKind::For(for_loop) => {
                        if let Some(name) = self.identifier_name_id(for_loop.variable) {
                            ConstantTable::add_write(&mut direct_writes, (scope, name), None);
                        }
                    }
                    _ => {}
                }
            }
        }

        (direct_writes, alias_sources, scope_writes)
    }

    fn resolve_constants(
        &mut self,
        direct_writes: &FxHashMap<ConstantVariable, ConstantWrite>,
        alias_sources: &[AliasSource],
        scope_writes: &[ScopeWrite],
    ) {
        let mut aliases = FxHashMap::default();
        let mut writes = direct_writes.clone();
        let mut dynamic_scopes = FxHashSet::default();
        let limit = alias_sources.len() + scope_writes.len() + 2;
        let mut is_stable = false;

        for _ in 0..limit {
            let mut next_aliases = aliases.clone();
            let mut next_writes = direct_writes.clone();
            let mut next_dynamic_scopes = FxHashSet::default();

            for source in alias_sources {
                let scopes = self.constant_scopes(
                    source.init,
                    source.scope,
                    &aliases,
                    &mut FxHashSet::default(),
                );

                next_aliases
                    .entry(source.variable)
                    .or_default()
                    .extend(scopes);
            }

            for write in scope_writes {
                let scopes = self.constant_scopes(
                    write.base,
                    write.scope,
                    &aliases,
                    &mut FxHashSet::default(),
                );

                for scope in scopes {
                    let key = match write.key {
                        ScopeKey::Name(name) => Some(name),
                        ScopeKey::Expression(site) => {
                            match self.constant_key_at(
                                site,
                                write.scope,
                                &writes,
                                &dynamic_scopes,
                                &mut FxHashSet::default(),
                            ) {
                                Some(ConstantKey::String(text)) => {
                                    Some(self.model.insert_name(&text))
                                }
                                Some(ConstantKey::Number(_)) => continue,
                                None => {
                                    next_dynamic_scopes.insert(scope);

                                    None
                                }
                            }
                        }
                    };
                    let Some(name) = key else {
                        continue;
                    };
                    let variable = (scope, name);

                    ConstantTable::add_write(&mut next_writes, variable, write.init);
                    if let Some(init) = write.init {
                        let values = self.constant_scopes(
                            init,
                            write.scope,
                            &aliases,
                            &mut FxHashSet::default(),
                        );

                        next_aliases.entry(variable).or_default().extend(values);
                    }
                }
            }

            if next_aliases == aliases
                && next_writes == writes
                && next_dynamic_scopes == dynamic_scopes
            {
                is_stable = true;
                break;
            }

            aliases = next_aliases;
            writes = next_writes;
            dynamic_scopes = next_dynamic_scopes;
        }

        if !is_stable {
            dynamic_scopes = std::iter::once(ScopeId::Global)
                .chain(self.model.functions().map(ScopeId::Function))
                .collect();
        }

        self.constants = ConstantTable {
            writes,
            dynamic_scopes,
        };
    }

    fn collect_scope_write(
        &self,
        target: NodeId,
        scope: ScopeId,
        init: Option<Site>,
        writes: &mut Vec<ScopeWrite>,
    ) {
        let (base, key) = match self.ast().kind(target) {
            NodeKind::Member(member) => {
                let Some(name) = self.identifier_name_id(member.identifier) else {
                    return;
                };

                (member.base, ScopeKey::Name(name))
            }
            NodeKind::Index(index) => (index.base, ScopeKey::Expression(self.site(index.index))),
            NodeKind::Parenthesis(parenthesis) => {
                return self.collect_scope_write(parenthesis.expression, scope, init, writes);
            }
            _ => return,
        };

        writes.push(ScopeWrite {
            base: self.site(base),
            scope,
            key,
            init,
        });
    }

    fn constant_scope(&self, site: Site) -> ScopeId {
        let ast = self.documents[site.document as usize].ast;

        match ast.node(site.node).scope {
            Some(scope) if scope != ast.root() => ScopeId::Function(
                self.model
                    .function_at(Site {
                        document: site.document,
                        node: scope,
                    })
                    .expect("declared function scope"),
            ),
            _ => self.top_level_scopes[site.document as usize],
        }
    }

    fn constant_scopes(
        &self,
        site: Site,
        scope: ScopeId,
        aliases: &FxHashMap<ConstantVariable, FxHashSet<ScopeId>>,
        stack: &mut FxHashSet<ConstantVariable>,
    ) -> FxHashSet<ScopeId> {
        let ast = self.documents[site.document as usize].ast;

        match ast.kind(site.node) {
            NodeKind::Parenthesis(parenthesis) => self.constant_scopes(
                Site {
                    document: site.document,
                    node: parenthesis.expression,
                },
                scope,
                aliases,
                stack,
            ),
            NodeKind::Ternary(ternary) => {
                let mut scopes = self.constant_scopes(
                    Site {
                        document: site.document,
                        node: ternary.then_branch,
                    },
                    scope,
                    aliases,
                    stack,
                );

                scopes.extend(self.constant_scopes(
                    Site {
                        document: site.document,
                        node: ternary.else_branch,
                    },
                    scope,
                    aliases,
                    stack,
                ));

                scopes
            }
            NodeKind::Identifier(identifier) => {
                let name = ast.resolve(identifier.name);

                match name {
                    GLOBALS => return FxHashSet::from_iter([ScopeId::Global]),
                    LOCALS => return FxHashSet::from_iter([scope]),
                    OUTER => return FxHashSet::from_iter([self.model.outer_scope(scope)]),
                    _ => {}
                }

                let name = self.atom_names[site.document as usize][identifier.name.index()];
                let Some(variable) = self
                    .model
                    .visible_scopes(scope)
                    .map(|scope| (scope, name))
                    .find(|variable| {
                        self.model.variable_by_id(variable.0, name).is_some()
                            || aliases.contains_key(variable)
                    })
                else {
                    return FxHashSet::default();
                };

                if !stack.insert(variable) {
                    return FxHashSet::default();
                }

                let scopes = aliases.get(&variable).cloned().unwrap_or_default();

                stack.remove(&variable);

                scopes
            }
            _ => FxHashSet::default(),
        }
    }

    pub(crate) fn constant_key(&self, node: NodeId) -> Option<ConstantKey<'a>> {
        self.constant_key_at(
            self.site(node),
            self.current_scope,
            &self.constants.writes,
            &self.constants.dynamic_scopes,
            &mut FxHashSet::default(),
        )
    }

    fn constant_key_at(
        &self,
        site: Site,
        scope: ScopeId,
        writes: &FxHashMap<ConstantVariable, ConstantWrite>,
        dynamic_scopes: &FxHashSet<ScopeId>,
        stack: &mut FxHashSet<ConstantVariable>,
    ) -> Option<ConstantKey<'a>> {
        let ast = self.documents[site.document as usize].ast;

        match ast.kind(site.node) {
            NodeKind::Literal(literal) => match &literal.value {
                LiteralValue::String(text) => Some(ConstantKey::String(ast.read(*text))),
                LiteralValue::Number(number) => {
                    let number = if literal.has_negation {
                        -number
                    } else {
                        *number
                    };

                    Some(ConstantKey::Number(KeyRef::from_number(number)))
                }
                _ => None,
            },
            NodeKind::Parenthesis(parenthesis) => self.constant_key_at(
                Site {
                    document: site.document,
                    node: parenthesis.expression,
                },
                scope,
                writes,
                dynamic_scopes,
                stack,
            ),
            NodeKind::Identifier(identifier) => {
                let name = self.atom_names[site.document as usize][identifier.name.index()];
                let variable = self
                    .model
                    .visible_scopes(scope)
                    .map(|scope| (scope, name))
                    .find(|variable| {
                        self.model.variable_by_id(variable.0, name).is_some()
                            || writes.contains_key(variable)
                    })?;
                let variable_scope = variable.0;
                let write = writes.get(&variable)?;

                if dynamic_scopes.contains(&variable_scope) || !stack.insert(variable) {
                    return None;
                }

                let value = if write.count == 1 {
                    write.init.and_then(|init| {
                        self.constant_key_at(
                            init,
                            self.constant_scope(init),
                            writes,
                            dynamic_scopes,
                            stack,
                        )
                    })
                } else {
                    None
                };

                stack.remove(&variable);

                value
            }
            NodeKind::Binary(binary) if binary.operator == BinaryOp::Add => {
                let left = self.constant_key_at(
                    Site {
                        document: site.document,
                        node: binary.left,
                    },
                    scope,
                    writes,
                    dynamic_scopes,
                    stack,
                )?;
                let right = self.constant_key_at(
                    Site {
                        document: site.document,
                        node: binary.right,
                    },
                    scope,
                    writes,
                    dynamic_scopes,
                    stack,
                )?;

                ConstantKey::concat(left, right)
            }
            _ => None,
        }
    }
}

impl ConstantTable {
    fn add_write(
        writes: &mut FxHashMap<ConstantVariable, ConstantWrite>,
        variable: ConstantVariable,
        init: Option<Site>,
    ) {
        let write = writes.entry(variable).or_default();

        write.count += 1;
        if write.count == 1 {
            write.init = init;
        }
    }
}
