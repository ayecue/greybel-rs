use greybel_core::{NodeId, NodeKind};
use meta_utils::BaseType;
use rustc_hash::FxHashSet;

use crate::diagnostic::DiagnosticKind;
use crate::ide::NameComparison;
use crate::infer::Inference;
use crate::infer::call::CallSite;
use crate::model::{KeyRef, MapId, MapOrigin};
use crate::types::{Type, TypeId};

impl Inference<'_> {
    pub(crate) fn validate_member(&mut self, node: NodeId, base: TypeId, key: KeyRef<'_>) {
        if self.is_missing_member(base, key) {
            let name = match key {
                KeyRef::String(name) => name.to_owned(),
                KeyRef::Number(bits) => f64::from_bits(bits).to_string(),
            };

            self.report(
                DiagnosticKind::UnknownMember,
                node,
                format!("Cannot find \"{name}\" in this map."),
            );
        }
    }

    /// Strings, lists and numbers have only their API members and those the program adds to `string`, `list` or
    /// `number`; any other name fails at runtime.
    pub(crate) fn validate_value_member(&mut self, node: NodeId, base: TypeId, name: &str) {
        let mut bases: Vec<BaseType> = Vec::new();

        for variant in self.types.variants(base).collect::<Vec<_>>() {
            match self.types.get(variant).base_type() {
                Some(base @ (BaseType::String | BaseType::List | BaseType::Number)) => {
                    if !bases.contains(&base) {
                        bases.push(base);
                    }
                }
                _ => return,
            }
        }

        if bases.is_empty()
            || bases.iter().any(|&base| {
                self.is_open_prototype(base) || self.lookup().has_base_member(base, name)
            })
        {
            return;
        }

        let kinds: Vec<&str> = bases.iter().map(|base| base.as_str()).collect();
        let members: Vec<String> = self
            .lookup()
            .members(base)
            .into_iter()
            .map(|member| member.name)
            .collect();
        let suggestions = NameComparison::new(name).closest(members.iter().map(String::as_str));
        let suggestion = match suggestions.as_slice() {
            [] => ".".to_owned(),
            names => format!(
                "; did you mean {}?",
                names
                    .iter()
                    .map(|name| format!("`{name}`"))
                    .collect::<Vec<_>>()
                    .join(" or ")
            ),
        };

        self.report(
            DiagnosticKind::UnknownMember,
            node,
            format!(
                "Cannot find \"{name}\" in {} values{suggestion}",
                kinds.join(" or ")
            ),
        );
    }

    fn is_open_prototype(&self, base: BaseType) -> bool {
        self.model.prototype(base).is_some_and(|map| {
            self.model
                .known_slot_type(self.model.map(map).dynamic_value)
                .is_some()
                || self.opaque_call_maps.contains(&map)
        })
    }

    pub(crate) fn validate_dynamic_map_method(&mut self, node: NodeId, base: TypeId) {
        let NodeKind::Member(member) = self.ast().kind(node) else {
            return;
        };
        let Some(name) = self.identifier_name(member.identifier) else {
            return;
        };
        let key = KeyRef::String(name);

        if key.is_isa() || self.lookup().has_map_member(key) {
            return;
        }

        let has_dynamic_keys =
            self.types
                .variants(base)
                .any(|variant| match *self.types.get(variant) {
                    Type::Map { .. } => true,
                    Type::Object(map) => {
                        let data = self.model.map(map);

                        self.model.known_slot_type(data.dynamic_value).is_some()
                            && self.model.known_slot_type(data.isa).is_none()
                            && !self.has_member_in_chain(map, key)
                    }
                    _ => false,
                });

        if has_dynamic_keys {
            self.report(
                DiagnosticKind::UnknownMember,
                member.identifier,
                format!(
                    "Map has no \"{name}\" method; use `map[key]` or the map API: `len`, `hasIndex`, `indexes`, `values`, `indexOf`, `remove`, `push`, `pop`, `replace`, `sum` and `shuffle`. A runtime key named \"{name}\" can still be indexed."
                ),
            );
        }
    }

    fn is_missing_member(&mut self, ty: TypeId, key: KeyRef<'_>) -> bool {
        if key.is_isa() {
            return false;
        }

        let is_missing_in_all = self.types.variants(ty).all(|variant| {
            let Type::Object(map) = *self.types.get(variant) else {
                return false;
            };

            self.is_missing_from_chain(map, key)
        });

        is_missing_in_all && ty != TypeId::NEVER && !self.lookup().has_map_member(key)
    }

    fn has_member_in_chain(&self, map: MapId, key: KeyRef<'_>) -> bool {
        if self.model.map(map).own_entry(key).is_some() {
            return true;
        }

        self.model
            .isa_chain(&self.types, map)
            .into_iter()
            .any(|map| self.model.map(map).own_entry(key).is_some())
    }

    fn is_missing_from_chain(&self, map: MapId, key: KeyRef<'_>) -> bool {
        let data = self.model.map(map);

        if !self.is_closed(map) || data.own_entry(key).is_some() {
            return false;
        }

        if self.model.known_slot_type(data.isa).is_none() {
            return true;
        }

        self.model
            .isa_chain(&self.types, map)
            .into_iter()
            .all(|map| self.is_closed(map) && self.model.map(map).own_entry(key).is_none())
    }

    fn is_closed(&self, map: MapId) -> bool {
        let data = self.model.map(map);

        matches!(data.origin, MapOrigin::Literal(_) | MapOrigin::New(_))
            && self.model.known_slot_type(data.dynamic_value).is_none()
            && !self.opaque_call_maps.contains(&map)
            && self.model.known_slot_type(data.isa).is_none_or(|isa| {
                self.types
                    .variants(isa)
                    .all(|parent| matches!(self.types.get(parent), Type::Object(_)))
            })
    }

    pub(crate) fn add_opaque_call_maps(&mut self, site: &CallSite<'_>, with_receiver: bool) {
        let mut types: Vec<TypeId> = site.arguments.to_vec();

        if with_receiver {
            types.extend(site.receiver.map(|receiver| receiver.ty));
        }

        let mut checked_types = FxHashSet::default();

        while let Some(ty) = types.pop() {
            if !checked_types.insert(ty) {
                continue;
            }

            match *self.types.get(ty) {
                Type::Object(map) => {
                    if self.opaque_call_maps.insert(map) {
                        self.pass.has_changes = true;
                    }
                }
                Type::List(item) => types.push(item),
                Type::Map { key, value } => types.extend([key, value]),
                Type::Union(_) => types.extend(self.types.variants(ty)),
                _ => {}
            }
        }
    }
}
