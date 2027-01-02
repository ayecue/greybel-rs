use greybel_core::{Ast, NodeId, NodeKind};
use greybel_symbols::names::SELF;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::analysis::Analysis;
use crate::analyzer::{Analyzer, TypeSourceSet, find_insertion_target, node_name, string_value};
use crate::member_access::MemberAccess;
use crate::model::{DocumentIndex, FunctionId, MapId, ScopeId, Site, SlotId};
use crate::types::{FunctionRef, Type, TypeId};

/// Traces receiver values backwards to names through which other programs can change their type.
pub(super) struct SourceSearch<'a> {
    analysis: &'a Analysis,
    asts: Vec<Option<&'a Ast>>,
    /// Value expressions assigned to each slot, including `push`/`insert` arguments and loop sequences.
    value_sites: FxHashMap<SlotId, Vec<Site>>,
    parameters: FxHashMap<SlotId, FunctionId>,
    call_sites: FxHashMap<Site, Vec<Site>>,
    /// Variable and member names that functions are assigned to, by function site.
    function_variables: FxHashMap<Site, Vec<&'a str>>,
    local_slots: FxHashSet<SlotId>,
    visited_slots: FxHashSet<SlotId>,
    visited_nodes: FxHashSet<Site>,
}

impl<'a> SourceSearch<'a> {
    pub(super) fn new(analyzer: Analyzer<'a>, analysis: &'a Analysis) -> Self {
        let db = analyzer.workspace().db();
        let model = analysis.model();
        let mut search = Self {
            analysis,
            asts: analysis
                .documents()
                .iter()
                .map(|file| file.parse(db).ast().map(|ast| &**ast))
                .collect(),
            value_sites: FxHashMap::default(),
            parameters: FxHashMap::default(),
            call_sites: FxHashMap::default(),
            function_variables: FxHashMap::default(),
            local_slots: FxHashSet::default(),
            visited_slots: FxHashSet::default(),
            visited_nodes: FxHashSet::default(),
        };

        for id in model.functions() {
            let data = model.function(id);

            if search.is_function(data.site) {
                search
                    .local_slots
                    .extend(model.variables(ScopeId::Function(id)).map(|(_, slot)| slot));
                search
                    .parameters
                    .extend(data.parameters.iter().map(|parameter| (parameter.slot, id)));
            }
        }

        for (document, ast) in (0..).zip(search.asts.clone()) {
            if let Some(ast) = ast {
                search.add_document(document, ast);
            }
        }

        search
    }

    fn add_document(&mut self, document: DocumentIndex, ast: &'a Ast) {
        for (node, data) in ast.nodes().iter() {
            match &data.kind {
                NodeKind::Assignment(assignment) => {
                    let name = node_name(ast, assignment.variable);

                    self.add_value(document, ast, assignment.variable, assignment.init, name);
                }
                NodeKind::MapEntry(entry) => {
                    let name = string_value(ast, entry.key);

                    self.add_value(document, ast, entry.key, entry.value, name);
                }
                NodeKind::For(for_loop) => {
                    self.add_value(document, ast, for_loop.variable, for_loop.sequence, None);
                }
                NodeKind::Call(call) => {
                    let functions = self.functions(Site {
                        document,
                        node: call.base,
                    });
                    let site = Site { document, node };

                    if let Some(receiver) = find_insertion_target(ast, call) {
                        for &argument in ast.list(call.arguments) {
                            if argument != receiver {
                                self.add_value(document, ast, receiver, argument, None);
                            }
                        }
                    }

                    for function in functions {
                        self.call_sites.entry(function).or_default().push(site);
                    }
                }
                _ => {}
            }
        }
    }

    fn add_value(
        &mut self,
        document: DocumentIndex,
        ast: &'a Ast,
        target: NodeId,
        value: NodeId,
        name: Option<&'a str>,
    ) {
        let value = Site {
            document,
            node: value,
        };

        for &slot in self.slots(document, ast, target) {
            self.value_sites.entry(slot).or_default().push(value);
        }

        if let Some(name) = name {
            for function in self.functions(value) {
                let names = self.function_variables.entry(function).or_default();

                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
    }

    pub(super) fn add_sources(
        &mut self,
        document: DocumentIndex,
        node: NodeId,
        sources: &mut TypeSourceSet,
    ) {
        let mut stack = vec![Site { document, node }];

        while let Some(site) = stack.pop() {
            let Some(ast) = self.asts[site.document as usize] else {
                continue;
            };

            if !self.visited_nodes.insert(site) {
                continue;
            }

            let to_site = |node| Site {
                document: site.document,
                node,
            };

            if matches!(ast.kind(site.node), NodeKind::Function(_)) {
                stack.extend(ast.descendants(site.node).filter_map(|node| {
                    let NodeKind::Return(statement) = ast.kind(node) else {
                        return None;
                    };

                    statement.argument.map(to_site)
                }));

                continue;
            }

            match ast.kind(site.node) {
                // Member values are followed through their slots instead of AST children.
                NodeKind::Map(_) => continue,
                NodeKind::Index(index) => stack.push(to_site(index.base)),
                // Arguments are reached through their parameter slots in `add_arguments`.
                NodeKind::Call(call) if !self.functions(to_site(call.base)).is_empty() => {
                    stack.push(to_site(call.base));
                }
                _ => stack.extend(ast.children(site.node).into_iter().map(to_site)),
            }

            let Some(name) = node_name(ast, site.node).filter(|&name| name != SELF) else {
                continue;
            };
            let slots = self.slots(site.document, ast, site.node);

            if slots.iter().all(|slot| !self.local_slots.contains(slot)) {
                sources.assigned_names.insert(name.to_owned());
            }

            for &slot in slots {
                if self.visited_slots.insert(slot) {
                    stack.extend(self.value_sites.get(&slot).into_iter().flatten().copied());
                    self.add_arguments(slot, &mut stack, sources);
                }
            }
        }
    }

    /// Follows a parameter to its argument at each call of the function.
    fn add_arguments(&self, parameter: SlotId, stack: &mut Vec<Site>, sources: &mut TypeSourceSet) {
        let Some(&id) = self.parameters.get(&parameter) else {
            return;
        };
        let data = self.analysis.model().function(id);

        self.add_callee_names(data.site, sources);

        for &site in self.call_sites.get(&data.site).into_iter().flatten() {
            let Some(ast) = self.asts[site.document as usize] else {
                continue;
            };
            let NodeKind::Call(call) = ast.kind(site.node) else {
                continue;
            };
            let is_method = matches!(
                ast.kind(call.base),
                NodeKind::Member(_) | NodeKind::Index(_)
            );
            let index = data
                .parameters(is_method)
                .iter()
                .position(|it| it.slot == parameter);

            if let Some(&node) = index.and_then(|index| ast.list(call.arguments).get(index)) {
                stack.push(Site {
                    document: site.document,
                    node,
                });
            }
        }
    }

    /// Declared parameter types with a member named in `names`, each with whether that member is in `known_slots`. A
    /// type is included if a map whose member is of the other kind has all required members: a call with that map links
    /// the two members.
    pub(super) fn find_declared_types(
        analysis: &Analysis,
        names: &FxHashSet<&str>,
        known_slots: &FxHashSet<SlotId>,
    ) -> FxHashMap<MapId, FxHashSet<bool>> {
        let (model, types) = (analysis.model(), analysis.types());
        let parameter_types: FxHashSet<TypeId> = model
            .functions()
            .flat_map(|id| &model.function(id).parameters)
            .map(|parameter| model.slot_type(parameter.slot))
            .collect();
        let declarations: FxHashSet<MapId> = parameter_types
            .into_iter()
            .flat_map(|ty| types.object_maps(ty))
            .filter(|&map| model.is_custom_type_map(map))
            .collect();
        let members_of = |map: MapId| {
            model
                .isa_chain(types, map)
                .into_iter()
                .flat_map(|map| &model.map(map).entries)
                .filter_map(|(key, &slot)| Some((key.as_key_ref().as_str()?, slot)))
                .collect::<Vec<_>>()
        };
        let kinds_of = |members: &[(&str, SlotId)]| {
            members
                .iter()
                .filter(|(name, _)| names.contains(name))
                .map(|(_, slot)| known_slots.contains(slot))
                .collect::<FxHashSet<bool>>()
        };
        let mut declared_types: FxHashMap<MapId, FxHashSet<bool>> = FxHashMap::default();
        let declarations: Vec<(MapId, FxHashSet<bool>, Vec<&str>)> = declarations
            .into_iter()
            .filter_map(|map| {
                let members = members_of(map);
                let kinds = kinds_of(&members);
                let required_names = members
                    .iter()
                    .filter(|(_, slot)| {
                        !types
                            .variants(model.slot_type(*slot))
                            .any(|variant| variant == TypeId::NULL)
                    })
                    .map(|&(name, _)| name)
                    .collect();

                (!kinds.is_empty()).then_some((map, kinds, required_names))
            })
            .collect();

        if declarations.is_empty() {
            return declared_types;
        }

        for map in model.maps() {
            let members = members_of(map);
            let kinds = kinds_of(&members);

            if kinds.is_empty() {
                continue;
            }

            let member_names: FxHashSet<&str> = members.iter().map(|&(name, _)| name).collect();

            for (declaration, declared_kinds, required_names) in &declarations {
                let other_kinds = declared_kinds
                    .iter()
                    .copied()
                    .filter(|is_known| kinds.contains(&!is_known));

                if required_names
                    .iter()
                    .all(|name| member_names.contains(name))
                {
                    declared_types
                        .entry(*declaration)
                        .or_default()
                        .extend(other_kinds);
                }
            }
        }

        declared_types
    }

    /// Functions of `document` with a parameter of one of `declared_types`, paired with the flags of that type.
    pub(super) fn find_functions(
        analysis: &Analysis,
        document: DocumentIndex,
        declared_types: &FxHashMap<MapId, FxHashSet<bool>>,
    ) -> Vec<(Site, bool)> {
        let (model, types) = (analysis.model(), analysis.types());

        if declared_types.is_empty() {
            return Vec::new();
        }

        model
            .functions()
            .map(|id| model.function(id))
            .filter(|data| data.site.document == document)
            .flat_map(|data| {
                data.parameters
                    .iter()
                    .flat_map(|parameter| types.object_maps(model.slot_type(parameter.slot)))
                    .filter_map(|map| declared_types.get(&map))
                    .flatten()
                    .map(|&is_known| (data.site, is_known))
                    .collect::<FxHashSet<_>>()
            })
            .collect()
    }

    pub(super) fn add_callee_names(&self, function: Site, sources: &mut TypeSourceSet) {
        let names = self.function_variables.get(&function).into_iter().flatten();

        sources
            .callee_names
            .extend(names.map(|&name| name.to_owned()));
    }

    pub(super) fn find_other_members(
        analysis: &Analysis,
        names: &FxHashSet<&str>,
        known_slots: &FxHashSet<SlotId>,
    ) -> FxHashSet<SlotId> {
        analysis
            .model()
            .map_entries()
            .filter(|(key, slot)| {
                !known_slots.contains(slot)
                    && key
                        .as_key_ref()
                        .as_str()
                        .is_some_and(|name| names.contains(name))
            })
            .map(|(_, slot)| slot)
            .collect()
    }

    /// Adds to `sources.owners` variable and member names whose values reach a member in `slots`, also following
    /// `sources.assigned_names`.
    pub(super) fn add_owners(&self, slots: &FxHashSet<SlotId>, sources: &mut TypeSourceSet) {
        let model = self.analysis.model();
        let modules = model
            .functions()
            .filter(|&id| !self.is_function(model.function(id).site))
            .map(ScopeId::Function);
        let variables = std::iter::once(ScopeId::Global)
            .chain(modules)
            .flat_map(|scope| model.variables(scope));
        let members = model
            .map_entries()
            .filter_map(|(key, slot)| Some((key.as_key_ref().as_str()?, slot)));
        let mut owner_search = OwnerSearch {
            analysis: self.analysis,
            slots,
            member_names: &sources.assigned_names,
            results: FxHashMap::default(),
        };
        let owners: Vec<&str> = variables
            .chain(members)
            .filter(|&(_, slot)| owner_search.is_owner(model.slot_type(slot), 0))
            .map(|(name, _)| name)
            .collect();

        sources.owners.extend(owners.into_iter().map(str::to_owned));
    }

    fn functions(&self, site: Site) -> Vec<Site> {
        self.analysis
            .node_type(site.document, site.node)
            .into_iter()
            .flat_map(|ty| self.analysis.types().function_refs(ty))
            .filter_map(|function| match function {
                FunctionRef::Body(id) => Some(self.analysis.model().function(id).site),
                _ => None,
            })
            .collect()
    }

    fn slots(&self, document: DocumentIndex, ast: &Ast, node: NodeId) -> &'a [SlotId] {
        let node = MemberAccess::strip_parentheses(ast, node);
        let node = MemberAccess::from_node(ast, node).map_or(node, |access| access.key);

        self.analysis.references().slots(Site { document, node })
    }

    fn is_function(&self, site: Site) -> bool {
        self.asts[site.document as usize]
            .is_some_and(|ast| matches!(ast.kind(site.node), NodeKind::Function(_)))
    }
}

struct OwnerSearch<'a> {
    analysis: &'a Analysis,
    slots: &'a FxHashSet<SlotId>,
    member_names: &'a FxHashSet<String>,
    results: FxHashMap<(TypeId, usize), bool>,
}

impl OwnerSearch<'_> {
    /// Maximum nesting depth searched through members, items and return types.
    const MAX_DEPTH: usize = 3;

    fn is_owner(&mut self, ty: TypeId, depth: usize) -> bool {
        if depth > Self::MAX_DEPTH {
            return false;
        }

        if let Some(&result) = self.results.get(&(ty, depth)) {
            return result;
        }

        let types = self.analysis.types();
        let result = types
            .variants(ty)
            .any(|variant| self.has_owner(types.get(variant), depth));

        self.results.insert((ty, depth), result);

        result
    }

    fn has_owner(&mut self, ty: &Type, depth: usize) -> bool {
        let (model, types) = (self.analysis.model(), self.analysis.types());
        let inner = match ty {
            Type::Object(map) => {
                return model.isa_chain(types, *map).into_iter().any(|map| {
                    model.map(map).entries.iter().any(|(key, slot)| {
                        let name = key.as_key_ref().as_str();

                        self.slots.contains(slot)
                            || name.is_some_and(|name| self.member_names.contains(name))
                                && self.is_owner(model.slot_type(*slot), depth + 1)
                    })
                });
            }
            Type::List(item) => *item,
            Type::Map { value, .. } => *value,
            Type::Function(FunctionRef::Body(id)) => {
                model.slot_type(model.function(*id).return_slot)
            }
            Type::Function(FunctionRef::Signature(id)) => model.declared_function(*id).return_type,
            _ => return false,
        };

        self.is_owner(inner, depth + 1)
    }
}
