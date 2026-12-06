use std::ops::{BitAnd, BitAndAssign, BitOr, Not};

use greybel_core::syntax::Call;
use greybel_core::{BinaryOp, LiteralValue, LogicalOp, NodeId, NodeKind, UnaryOp};
use greybel_symbols::names::HAS_INDEX;
use greybel_symbols::types;
use rustc_hash::FxHashMap;

use super::AccessPath;
use crate::infer::Inference;
use crate::model::{DocumentIndex, MapId, Site, SlotId};
use crate::types::{FunctionRef, LiteralType, Type, TypeId, TypeTable};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct KindSet(u8);

impl KindSet {
    pub(crate) const ALL: Self = Self((1 << 7) - 1);
    const CLASS: Self = Self(1 << 6);
    const FUNCTION: Self = Self(1 << 4);
    const LIST: Self = Self(1 << 2);
    const MAP: Self = Self(1 << 3);
    pub(crate) const NONE: Self = Self(0);
    pub(crate) const NULL: Self = Self(1 << 5);
    const NUMBER: Self = Self(1);
    const STRING: Self = Self(1 << 1);

    pub(crate) fn from_type(ty: &Type) -> Self {
        match ty {
            Type::Number | Type::Literal(LiteralType::Number(_)) => Self::NUMBER,
            Type::String | Type::Literal(LiteralType::String(_)) => Self::STRING,
            Type::List(_) => Self::LIST,
            Type::Map { .. } | Type::Object(_) => Self::MAP,
            Type::Function(_) => Self::FUNCTION,
            Type::Null => Self::NULL,
            Type::Never => Self::NONE,
            Type::Class(_) => Self::CLASS,
            Type::Unknown | Type::Any | Type::Union(_) | Type::TypeParameter { .. } => Self::ALL,
        }
    }

    fn from_type_name(name: &str) -> Self {
        match name {
            types::NUMBER => Self::NUMBER,
            types::STRING => Self::STRING,
            types::LIST => Self::LIST,
            types::MAP => Self::MAP,
            types::FUNCTION => Self::FUNCTION,
            types::NULL => Self::NULL,
            _ => Self::MAP | Self::CLASS,
        }
    }

    fn from_type_map_name(name: &str) -> Option<Self> {
        Some(match name {
            types::NUMBER => Self::NUMBER,
            types::STRING => Self::STRING,
            types::LIST => Self::LIST,
            types::MAP => Self::MAP | Self::CLASS,
            types::FUNC_REF => Self::FUNCTION,
            _ => return None,
        })
    }
}

impl BitAnd for KindSet {
    type Output = Self;

    fn bitand(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
}

impl BitAndAssign for KindSet {
    fn bitand_assign(&mut self, other: Self) {
        self.0 &= other.0;
    }
}

impl BitOr for KindSet {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl Not for KindSet {
    type Output = Self;

    fn not(self) -> Self {
        Self(Self::ALL.0 & !self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum IsaTest {
    #[default]
    Unknown,
    Instance(MapId),
    NonInstance(MapId),
}

impl IsaTest {
    pub(crate) fn and(self, other: Self) -> Self {
        match self {
            Self::Unknown => other,
            _ => self,
        }
    }

    pub(crate) fn or(self, other: Self) -> Self {
        if self == other { self } else { Self::Unknown }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum VariantTest {
    #[default]
    Unknown,
    Only(TypeId),
    Except(TypeId),
}

impl VariantTest {
    pub(crate) fn and(self, other: Self, types: &mut TypeTable) -> Self {
        match (self, other) {
            (Self::Unknown, test) | (test, Self::Unknown) => test,
            (Self::Only(left), Self::Only(right)) => Self::Only(Self::common(types, left, right)),
            (Self::Except(left), Self::Except(right)) => Self::Except(types.union(left, right)),
            (Self::Only(only), Self::Except(except)) | (Self::Except(except), Self::Only(only)) => {
                Self::Only(Self::difference(types, only, except))
            }
        }
    }

    pub(crate) fn or(self, other: Self, types: &mut TypeTable) -> Self {
        match (self, other) {
            (Self::Only(left), Self::Only(right)) => Self::Only(types.union(left, right)),
            (Self::Except(left), Self::Except(right)) => {
                let common = Self::common(types, left, right);

                if common == TypeId::NEVER {
                    Self::Unknown
                } else {
                    Self::Except(common)
                }
            }
            _ => Self::Unknown,
        }
    }

    fn common(types: &mut TypeTable, left: TypeId, right: TypeId) -> TypeId {
        let right: Vec<TypeId> = types.variants(right).collect();
        let common: Vec<TypeId> = types
            .variants(left)
            .filter(|variant| right.contains(variant))
            .collect();

        types.union_all(common)
    }

    fn difference(types: &mut TypeTable, left: TypeId, right: TypeId) -> TypeId {
        let right: Vec<TypeId> = types.variants(right).collect();
        let remainder: Vec<TypeId> = types
            .variants(left)
            .filter(|variant| !right.contains(variant))
            .collect();

        types.union_all(remainder)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Restriction {
    pub kinds: KindSet,
    pub isa: IsaTest,
    pub literal: VariantTest,
    pub type_name: VariantTest,
}

impl Restriction {
    const ALL: Self = Self::from_kinds(KindSet::ALL);

    const fn from_kinds(kinds: KindSet) -> Self {
        Self {
            kinds,
            isa: IsaTest::Unknown,
            literal: VariantTest::Unknown,
            type_name: VariantTest::Unknown,
        }
    }

    fn and(self, other: Self, types: &mut TypeTable) -> Self {
        Self {
            kinds: self.kinds & other.kinds,
            isa: self.isa.and(other.isa),
            literal: self.literal.and(other.literal, types),
            type_name: self.type_name.and(other.type_name, types),
        }
    }

    fn or(self, other: Self, types: &mut TypeTable) -> Self {
        Self {
            kinds: self.kinds | other.kinds,
            isa: self.isa.or(other.isa),
            literal: self.literal.or(other.literal, types),
            type_name: self.type_name.or(other.type_name, types),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct FactTable(FxHashMap<AccessPath, Restriction>);

impl FactTable {
    fn from_path(path: AccessPath, restriction: Restriction) -> Self {
        Self(FxHashMap::from_iter([(path, restriction)]))
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&AccessPath, Restriction)> + '_ {
        self.0
            .iter()
            .map(|(path, &restriction)| (path, restriction))
    }

    pub(crate) fn intersection(&self, other: &Self, types: &mut TypeTable) -> Self {
        let mut facts = self.0.clone();

        for (path, &restriction) in &other.0 {
            let fact = facts.entry(path.clone()).or_insert(Restriction::ALL);

            *fact = fact.and(restriction, types);
        }

        Self(facts)
    }

    fn union(&self, other: &Self, types: &mut TypeTable) -> Self {
        Self(
            self.0
                .iter()
                .filter_map(|(path, &restriction)| {
                    Some((path.clone(), restriction.or(*other.0.get(path)?, types)))
                })
                .collect(),
        )
    }
}

#[derive(Default)]
pub(crate) struct GuardTable {
    restricted_types: FxHashMap<(TypeId, KindSet), TypeId>,
    calls: FxHashMap<(DocumentIndex, NodeId), (usize, TypeId)>,
}

impl GuardTable {
    pub(crate) fn insert_call(&mut self, site: Site, parameter: usize, ty: TypeId) {
        self.calls
            .insert((site.document, site.node), (parameter, ty));
    }

    fn call(&self, site: Site) -> Option<(usize, TypeId)> {
        self.calls.get(&(site.document, site.node)).copied()
    }

    pub(crate) fn restrict_to_kinds(
        &mut self,
        types: &mut TypeTable,
        ty: TypeId,
        kinds: KindSet,
    ) -> TypeId {
        if kinds == KindSet::ALL {
            return ty;
        }

        if ty == TypeId::ANY || ty == TypeId::UNKNOWN {
            return match kinds {
                KindSet::NUMBER => TypeId::NUMBER,
                KindSet::STRING => TypeId::STRING,
                KindSet::NULL => TypeId::NULL,
                KindSet::LIST => types.list(TypeId::ANY),
                KindSet::FUNCTION => types.function(FunctionRef::Any),
                _ => ty,
            };
        }

        if let Some(&kinds_type) = self.restricted_types.get(&(ty, kinds)) {
            return kinds_type;
        }

        let variants: Vec<TypeId> = types
            .variants(ty)
            .filter(|&variant| match types.get(variant) {
                Type::Any => true,
                other => KindSet::from_type(other) & kinds != KindSet::NONE,
            })
            .collect();
        let kinds_type = types.union_all(variants);

        self.restricted_types.insert((ty, kinds), kinds_type);

        kinds_type
    }
}

#[derive(Default)]
pub(crate) struct Guard {
    pub true_facts: FactTable,
    pub false_facts: FactTable,
}

impl Guard {
    fn from_kinds(path: AccessPath, kinds: KindSet) -> Self {
        Self {
            true_facts: FactTable::from_path(path.clone(), Restriction::from_kinds(kinds)),
            false_facts: FactTable::from_path(path, Restriction::from_kinds(!kinds)),
        }
    }

    fn from_truthiness(path: AccessPath) -> Self {
        Self {
            true_facts: FactTable::from_path(path, Restriction::from_kinds(!KindSet::NULL)),
            false_facts: FactTable::default(),
        }
    }

    fn from_isa(path: AccessPath, class: Option<MapId>) -> Self {
        let restriction = |kinds, isa| Restriction {
            kinds,
            isa,
            literal: VariantTest::Unknown,
            type_name: VariantTest::Unknown,
        };

        Self {
            true_facts: FactTable::from_path(
                path.clone(),
                restriction(
                    KindSet::MAP | KindSet::CLASS,
                    class.map_or(IsaTest::Unknown, IsaTest::Instance),
                ),
            ),
            false_facts: FactTable::from_path(
                path,
                restriction(
                    KindSet::ALL,
                    class.map_or(IsaTest::Unknown, IsaTest::NonInstance),
                ),
            ),
        }
    }

    fn from_type_name_test(path: AccessPath, kinds: KindSet, type_name: TypeId) -> Self {
        Self {
            true_facts: FactTable::from_path(
                path.clone(),
                Restriction {
                    type_name: VariantTest::Only(type_name),
                    ..Restriction::from_kinds(kinds)
                },
            ),
            false_facts: FactTable::from_path(
                path,
                Restriction {
                    type_name: VariantTest::Except(type_name),
                    ..Restriction::ALL
                },
            ),
        }
    }

    fn negate(self) -> Self {
        Self {
            true_facts: self.false_facts,
            false_facts: self.true_facts,
        }
    }
}

enum IsaOperand {
    Kinds(KindSet),
    Map(Option<MapId>),
}

impl Inference<'_> {
    pub(crate) fn condition_guard(&mut self, condition: NodeId) -> Guard {
        let ast = self.ast();

        match ast.kind(condition) {
            NodeKind::Parenthesis(parenthesis) => self.condition_guard(parenthesis.expression),
            NodeKind::Unary(unary) if unary.operator == UnaryOp::Not => {
                self.condition_guard(unary.argument).negate()
            }
            NodeKind::Logical(_) => {
                let chain = ast.operator_chain(condition);
                let mut guard = self.condition_guard(chain.first);
                let mut left = chain.first;

                for &link in &chain.links {
                    guard = match ast.kind(link) {
                        NodeKind::Logical(logical) => {
                            let right = self.condition_guard(logical.right);

                            self.logical_guard(logical.operator, &guard, &right)
                        }
                        NodeKind::Binary(binary) => {
                            self.equality_guard(binary.operator, left, binary.right)
                        }
                        _ => Guard::default(),
                    };
                    left = link;
                }

                guard
            }
            NodeKind::Isa(isa) => {
                let Some(path) = self.access_path(isa.left) else {
                    return Guard::default();
                };

                match self.isa_operand(isa.right) {
                    Some(IsaOperand::Kinds(kinds)) => Guard::from_kinds(path, kinds),
                    Some(IsaOperand::Map(class)) => Guard::from_isa(path, class),
                    None => Guard::default(),
                }
            }
            NodeKind::Binary(binary) => {
                self.equality_guard(binary.operator, binary.left, binary.right)
            }
            NodeKind::ComparisonGroup(group) => {
                match (&group.operators[..], ast.list(group.expressions)) {
                    ([operator], [left, right]) => self.equality_guard(*operator, *left, *right),
                    _ => Guard::default(),
                }
            }
            NodeKind::Identifier(_) | NodeKind::Member(_) | NodeKind::Index(_) => self
                .access_path(condition)
                .map_or_else(Guard::default, Guard::from_truthiness),
            NodeKind::Call(call) => {
                if let Some(path) = self.has_index_test(call) {
                    return Guard {
                        true_facts: FactTable::from_path(path, Restriction::ALL),
                        false_facts: FactTable::default(),
                    };
                }

                let Some((index, ty)) = self.flow.guards.call(self.position.site(condition)) else {
                    return Guard::default();
                };
                let Some(path) = ast
                    .list(call.arguments)
                    .get(index)
                    .and_then(|&argument| self.access_path(argument))
                else {
                    return Guard::default();
                };

                self.type_guard(path, ty)
            }
            _ => Guard::default(),
        }
    }

    pub(crate) fn logical_guard(
        &mut self,
        operator: LogicalOp,
        left: &Guard,
        right: &Guard,
    ) -> Guard {
        match operator {
            LogicalOp::And => Guard {
                true_facts: left
                    .true_facts
                    .intersection(&right.true_facts, &mut self.types),
                false_facts: self.union_facts(&left.false_facts, &right.false_facts),
            },
            LogicalOp::Or => Guard {
                true_facts: self.union_facts(&left.true_facts, &right.true_facts),
                false_facts: left
                    .false_facts
                    .intersection(&right.false_facts, &mut self.types),
            },
        }
    }

    fn type_guard(&self, path: AccessPath, ty: TypeId) -> Guard {
        let maps: Vec<MapId> = self.types.object_maps(ty).collect();

        if let [map] = maps[..]
            && self.types.variants(ty).count() == 1
        {
            return Guard::from_isa(path, Some(map));
        }

        let kinds = self
            .types
            .variants(ty)
            .fold(KindSet::NONE, |kinds, variant| {
                kinds | KindSet::from_type(self.types.get(variant))
            });

        Guard::from_kinds(path, kinds)
    }

    fn equality_guard(&mut self, operator: BinaryOp, left: NodeId, right: NodeId) -> Guard {
        let comparison = match operator {
            BinaryOp::Equal | BinaryOp::NotEqual => self
                .comparison_guard(left, right)
                .or_else(|| self.comparison_guard(right, left)),
            _ => None,
        };
        let guard = match comparison {
            Some(guard) => guard,
            None => match operator {
                BinaryOp::Equal | BinaryOp::NotEqual => self
                    .literal_guard(left, right)
                    .or_else(|| self.literal_guard(right, left)),
                _ => None,
            }
            .unwrap_or_default(),
        };

        if operator == BinaryOp::NotEqual {
            guard.negate()
        } else {
            guard
        }
    }

    /// `x == null`, or `typeof(x) == "name"` with a built-in kind, an API class such as `shell`, a custom type,
    /// or another name a map's `classID` can give.
    fn comparison_guard(&mut self, subject: NodeId, against: NodeId) -> Option<Guard> {
        let ast = self.ast();
        let NodeKind::Literal(literal) = ast.kind(against) else {
            return None;
        };

        match (&literal.value, ast.kind(subject)) {
            (LiteralValue::Nil, _) => {
                Some(Guard::from_kinds(self.access_path(subject)?, KindSet::NULL))
            }
            (LiteralValue::String(name), NodeKind::Call(call)) => {
                if self.identifier_name(call.base)? != "typeof" || call.arguments.len() != 1 {
                    return None;
                }

                let name = ast.read(*name);
                let path = self.access_path(ast.list(call.arguments)[0])?;

                Some(match self.resolve_named_type(&name) {
                    Some((kinds, type_name)) => Guard::from_type_name_test(path, kinds, type_name),
                    None => Guard::from_kinds(path, KindSet::from_type_name(&name)),
                })
            }
            _ => None,
        }
    }

    fn resolve_named_type(&mut self, name: &str) -> Option<(KindSet, TypeId)> {
        if let Some(class) = self.program.api.class_name(name) {
            return Some((KindSet::CLASS, self.types.insert(Type::Class(class))));
        }

        let map = self.model.custom_type(name)?.map;

        Some((KindSet::MAP, self.object_type(map)))
    }

    /// `x.hasIndex("k")` or `hasIndex(x, "k")`: the path `x.k`.
    fn has_index_test(&mut self, call: &Call) -> Option<AccessPath> {
        let ast = self.ast();
        let (subject, argument) = match (ast.kind(call.base), ast.list(call.arguments)) {
            (NodeKind::Member(member), &[argument])
                if ast.text(member.identifier) == Some(HAS_INDEX) =>
            {
                (member.base, argument)
            }
            (NodeKind::Identifier(_), &[subject, argument])
                if self.identifier_name(call.base) == Some(HAS_INDEX) =>
            {
                (subject, argument)
            }
            _ => return None,
        };
        let NodeKind::Literal(literal) = ast.kind(argument) else {
            return None;
        };
        let LiteralValue::String(text) = &literal.value else {
            return None;
        };
        let name = self.model.insert_name(&ast.read(*text));

        Some(self.access_path(subject)?.with_member(name))
    }

    fn read_type(&self, node: NodeId) -> TypeId {
        let ast = self.ast();
        let node = match ast.kind(node) {
            NodeKind::Parenthesis(parenthesis) => return self.read_type(parenthesis.expression),
            NodeKind::Unary(unary) if unary.operator == UnaryOp::AddressOf => unary.argument,
            _ => node,
        };

        self.node_types
            .get(self.position.site(node))
            .unwrap_or(TypeId::ANY)
    }

    fn literal_guard(&mut self, subject: NodeId, against: NodeId) -> Option<Guard> {
        let ast = self.ast();
        let NodeKind::Literal(literal) = ast.kind(against) else {
            return None;
        };
        let kinds = match literal.value {
            LiteralValue::String(_) => KindSet::STRING,
            LiteralValue::Number(_) => KindSet::NUMBER,
            _ => return None,
        };
        let path = self.access_path(subject)?;
        let ty = match path.variable_slot() {
            Some(slot) => match self.flow.state.fact(slot) {
                Some(fact) => self.fact_type(slot, fact),
                None => self.model.slot_type(slot),
            },
            None => self.read_type(subject),
        };
        let (mut has_literals, mut other_kinds) = (false, false);

        for variant in self.types.variants(ty) {
            match self.types.get(variant) {
                Type::Literal(_) => has_literals = true,
                other => other_kinds |= KindSet::from_type(other) & kinds == KindSet::NONE,
            }
        }

        if !has_literals {
            return other_kinds.then(|| Guard {
                true_facts: FactTable::from_path(path, Restriction::from_kinds(kinds)),
                false_facts: FactTable::default(),
            });
        }

        let literal = self.literal_type_of(against)?;

        Some(Guard {
            true_facts: FactTable::from_path(
                path.clone(),
                Restriction {
                    literal: VariantTest::Only(literal),
                    ..Restriction::from_kinds(kinds)
                },
            ),
            false_facts: FactTable::from_path(
                path,
                Restriction {
                    literal: VariantTest::Except(literal),
                    ..Restriction::ALL
                },
            ),
        })
    }

    fn union_facts(&mut self, left: &FactTable, right: &FactTable) -> FactTable {
        match (self.is_impossible(left), self.is_impossible(right)) {
            (true, false) => right.clone(),
            (false, true) => left.clone(),
            (true, true) => left.intersection(right, &mut self.types),
            (false, false) => left.union(right, &mut self.types),
        }
    }

    pub(crate) fn restrict_to_literals(&mut self, ty: TypeId, test: VariantTest) -> TypeId {
        let (literals, only) = match test {
            VariantTest::Unknown => return ty,
            VariantTest::Only(literals) => (literals, true),
            VariantTest::Except(literals) => (literals, false),
        };

        if !self
            .types
            .variants(ty)
            .any(|variant| matches!(self.types.get(variant), Type::Literal(_)))
        {
            return ty;
        }

        let literals: Vec<TypeId> = self.types.variants(literals).collect();
        let matches: Vec<TypeId> = self
            .types
            .variants(ty)
            .filter(|&variant| {
                !matches!(self.types.get(variant), Type::Literal(_))
                    || literals.contains(&variant) == only
            })
            .collect();

        self.types.union_all(matches)
    }

    fn is_impossible(&self, facts: &FactTable) -> bool {
        facts.0.iter().any(|(path, &Restriction { kinds, .. })| {
            let Some(slot) = path.variable_slot() else {
                return false;
            };
            let fact = self.flow.state.fact(slot);
            let allowed_kinds = fact.map_or(KindSet::ALL, |fact| fact.kinds);
            let ty = fact
                .and_then(|fact| fact.assignment)
                .unwrap_or_else(|| self.model.slot_type(slot));

            if ty == TypeId::ANY || ty == TypeId::UNKNOWN {
                return kinds & allowed_kinds == KindSet::NONE;
            }

            let present = self.types.variants(ty).fold(KindSet::NONE, |acc, variant| {
                match self.types.get(variant) {
                    Type::Any | Type::Unknown => acc | KindSet::ALL,
                    other => acc | KindSet::from_type(other),
                }
            });

            present & allowed_kinds & kinds == KindSet::NONE
        })
    }

    pub(crate) fn access_path(&mut self, node: NodeId) -> Option<AccessPath> {
        match self.ast().kind(node) {
            NodeKind::Identifier(_) => self.identifier_slot(node).map(AccessPath::from_slot),
            NodeKind::Parenthesis(parenthesis) => self.access_path(parenthesis.expression),
            NodeKind::Unary(unary) if unary.operator == UnaryOp::AddressOf => {
                self.access_path(unary.argument)
            }
            NodeKind::Member(_) | NodeKind::Index(_) => self.member_access_path(node, None),
            _ => None,
        }
    }

    fn identifier_slot(&self, node: NodeId) -> Option<SlotId> {
        self.resolve_variable(self.identifier_name_id(node)?)
    }

    fn isa_operand(&self, node: NodeId) -> Option<IsaOperand> {
        let name = self.identifier_name(node)?;
        let Some(slot) = self.resolve_variable(self.identifier_name_id(node)?) else {
            return KindSet::from_type_map_name(name).map(IsaOperand::Kinds);
        };
        let ty = self
            .flow
            .state
            .fact(slot)
            .and_then(|fact| fact.assignment)
            .unwrap_or_else(|| self.model.slot_type(slot));
        let mut maps = self.types.object_maps(ty);
        let class = match (maps.next(), maps.next()) {
            (Some(map), None) if self.types.variants(ty).count() == 1 => Some(map),
            _ => None,
        };

        Some(IsaOperand::Map(class))
    }

    /// Retains the variants of the type `typeof` names, instances of a custom type included, or removes them; a value
    /// of no matching variant becomes that type.
    pub(crate) fn restrict_to_type_name(&mut self, ty: TypeId, test: VariantTest) -> TypeId {
        let (type_name, only) = match test {
            VariantTest::Unknown => return ty,
            VariantTest::Only(type_name) => (type_name, true),
            VariantTest::Except(type_name) => (type_name, false),
        };
        let name_variants: Vec<TypeId> = self.types.variants(type_name).collect();
        let name_maps: Vec<MapId> = self.types.object_maps(type_name).collect();
        let variants: Vec<TypeId> = self
            .types
            .variants(ty)
            .filter(|&variant| {
                let is_named = name_variants.contains(&variant)
                    || self.types.object_map(variant).is_some_and(|map| {
                        self.model
                            .isa_chain(&self.types, map)
                            .iter()
                            .any(|parent| name_maps.contains(parent))
                    });

                is_named == only
            })
            .collect();

        if only && variants.is_empty() {
            return type_name;
        }

        self.types.union_all(variants)
    }

    pub(crate) fn restrict_to_isa(&mut self, ty: TypeId, test: IsaTest) -> TypeId {
        let (class, has) = match test {
            IsaTest::Unknown => return ty,
            IsaTest::Instance(class) => (class, true),
            IsaTest::NonInstance(class) => (class, false),
        };
        let variants: Vec<TypeId> = self
            .types
            .variants(ty)
            .filter(|&variant| {
                let instance = self.types.object_map(variant).is_some_and(|map| {
                    map != class && self.model.isa_chain(&self.types, map).contains(&class)
                });

                instance == has
            })
            .collect();

        if has && variants.is_empty() {
            return self.object_type(class);
        }

        self.types.union_all(variants)
    }
}
