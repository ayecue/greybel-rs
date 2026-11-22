use std::collections::{HashMap, HashSet};

use super::AdditionTable;
use crate::error::DefinitionError;
use crate::model::{Field, Member, Payload, Schema, Span, TypeKind, TypeRef, Variant};

/// How a minor version may change a type compared with the previous minor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ComparisonMode {
    /// Fields, variants and members may be appended.
    Append,
    /// No field, variant or member may be added.
    Exact,
}

/// Compares the types of a minor version with those of the previous minor, and records the minor that introduced each
/// field, variant and member. A minor may only append optional or defaulted fields, variants, members and types, and
/// may not rename types, fields, variants or members, which the JSON codec writes by name.
pub struct TypeComparison<'a> {
    older: &'a Schema,
    old_additions: &'a AdditionTable,
    newer: &'a Schema,
    minor: u16,
    exact_description: &'static str,
    pairs: HashMap<usize, usize>,
    compared_types: HashSet<(usize, ComparisonMode)>,
    additions: AdditionTable,
}

impl<'a> TypeComparison<'a> {
    #[must_use]
    pub fn new(
        older: &'a Schema,
        old_additions: &'a AdditionTable,
        newer: &'a Schema,
        minor: u16,
    ) -> Self {
        Self {
            older,
            old_additions,
            newer,
            minor,
            exact_description: "a type with a fixed layout",
            pairs: HashMap::new(),
            compared_types: HashSet::new(),
            additions: AdditionTable::default(),
        }
    }

    /// Sets the description of the types compared with [`ComparisonMode::Exact`] in addition errors.
    #[must_use]
    pub fn with_exact_description(mut self, description: &'static str) -> Self {
        self.exact_description = description;

        self
    }

    #[must_use]
    pub fn minor(&self) -> u16 {
        self.minor
    }

    #[must_use]
    pub fn into_additions(self) -> AdditionTable {
        self.additions
    }

    /// Rejects an import of another major of a schema than the previous minor imports, or of an older minor.
    pub fn compare_imports(&self) -> Result<(), DefinitionError> {
        for import in self.newer.imports() {
            let Some(old) = self
                .older
                .imports()
                .iter()
                .find(|old| old.name == import.name)
            else {
                continue;
            };

            if import.version.major != old.version.major || import.version.minor < old.version.minor
            {
                return Err(DefinitionError::new(
                    import.span(),
                    format!(
                        "imports `{} {}` where the previous minor imports {}; a minor may only import a newer minor of the same major",
                        import.name, import.version, old.version
                    ),
                ));
            }
        }

        Ok(())
    }

    /// Compares each unpaired newer type with the older type of its name. With `removal_check`, an older type missing
    /// from the newer version is an error.
    pub fn compare_by_name(&mut self, removal_check: bool) -> Result<(), DefinitionError> {
        let (older, newer) = (self.older, self.newer);
        let matched_old_indices: HashSet<usize> = self.pairs.values().copied().collect();

        for (new_index, declaration) in newer.types().iter().enumerate() {
            if self.pairs.contains_key(&new_index) {
                continue;
            }

            let Some(old_index) = self.find_old_index(&declaration.name) else {
                continue;
            };

            if matched_old_indices.contains(&old_index) {
                continue;
            }

            self.compare_type(old_index, new_index, ComparisonMode::Append)?;
        }

        if removal_check
            && let Some(old_extra) = older
                .types()
                .iter()
                .find(|old| newer.find_declaration(&old.name).is_none())
        {
            return Err(DefinitionError::new(
                Span::default(),
                format!("removes the type `{}`", old_extra.name),
            ));
        }

        Ok(())
    }

    pub fn compare_types(
        &mut self,
        old: &TypeRef,
        new: &TypeRef,
        mode: ComparisonMode,
        span: Span,
        what: &str,
    ) -> Result<(), DefinitionError> {
        match (old, new) {
            (TypeRef::Bool, TypeRef::Bool)
            | (TypeRef::Char, TypeRef::Char)
            | (TypeRef::String(_), TypeRef::String(_))
            | (TypeRef::Bytes(_), TypeRef::Bytes(_)) => Ok(()),
            (TypeRef::Number(old, _), TypeRef::Number(new, _)) if old == new => Ok(()),
            (TypeRef::List(old, _), TypeRef::List(new, _))
            | (TypeRef::Nullable(old), TypeRef::Nullable(new)) => {
                self.compare_types(old, new, mode, span, what)
            }
            (
                TypeRef::Record {
                    key: old_key,
                    value: old,
                    ..
                },
                TypeRef::Record {
                    key: new_key,
                    value: new,
                    ..
                },
            ) => {
                self.compare_types(old_key, new_key, mode, span, what)?;

                self.compare_types(old, new, mode, span, what)
            }
            (TypeRef::Declared(old), TypeRef::Declared(new)) => {
                match (self.find_old_index(old), self.new_index(new)) {
                    (Some(old), Some(new)) => self.compare_type(old, new, mode),
                    _ => Err(DefinitionError::new(span, format!("changes {what}"))),
                }
            }
            _ => Err(DefinitionError::new(
                span,
                format!("changes the type of {what}"),
            )),
        }
    }

    fn compare_type(
        &mut self,
        old_index: usize,
        new_index: usize,
        mode: ComparisonMode,
    ) -> Result<(), DefinitionError> {
        let (older, newer) = (self.older, self.newer);
        let old = &older.types()[old_index];
        let new = &newer.types()[new_index];

        match self.pairs.get(&new_index) {
            Some(&matched_old_index) if matched_old_index != old_index => {
                return Err(DefinitionError::new(
                    new.span(),
                    format!(
                        "`{}` replaces both `{}` and `{}`",
                        new.name,
                        older.types()[matched_old_index].name,
                        old.name
                    ),
                ));
            }
            _ => {}
        }

        if old.name != new.name {
            return Err(DefinitionError::new(
                new.span(),
                format!("renames the type `{}` to `{}`", old.name, new.name),
            ));
        }

        Self::verify_same_renames(
            old.renames.as_deref(),
            new.renames.as_deref(),
            &new.name,
            new.span(),
        )?;
        self.pairs.insert(new_index, old_index);
        if !self.compared_types.insert((new_index, mode)) {
            return Ok(());
        }

        match (&old.kind, &new.kind) {
            (
                TypeKind::Struct {
                    parent: old_parent,
                    fields: old_fields,
                },
                TypeKind::Struct {
                    parent: new_parent,
                    fields: new_fields,
                },
            ) => {
                match (old_parent, new_parent) {
                    (None, None) => {}
                    (Some(old_parent), Some(new_parent)) => self.compare_types(
                        &TypeRef::Declared(old_parent.clone()),
                        &TypeRef::Declared(new_parent.clone()),
                        mode,
                        new.span(),
                        &format!("the struct `{}` extends", new.name),
                    )?,
                    _ => {
                        return Err(DefinitionError::new(
                            new.span(),
                            format!("changes whether `{}` extends a struct", new.name),
                        ));
                    }
                }

                self.compare_fields(old_fields, new_fields, mode, new.span())
            }
            (TypeKind::Union(old_variants), TypeKind::Union(new_variants)) => {
                self.compare_variants(old_variants, new_variants, mode, new.span())
            }
            (TypeKind::Enumeration(old_members), TypeKind::Enumeration(new_members)) => {
                self.compare_members(old_members, new_members, mode, new.span())
            }
            _ => Err(DefinitionError::new(
                new.span(),
                format!(
                    "changes whether `{}` is a struct, a union or an enumeration",
                    new.name
                ),
            )),
        }
    }

    fn verify_same_renames(
        old: Option<&str>,
        new: Option<&str>,
        name: &str,
        span: Span,
    ) -> Result<(), DefinitionError> {
        if old == new {
            return Ok(());
        }

        Err(DefinitionError::new(
            span,
            format!("changes the previous major's item that `{name}` renames"),
        ))
    }

    pub fn compare_fields(
        &mut self,
        old: &[Field],
        new: &[Field],
        mode: ComparisonMode,
        span: Span,
    ) -> Result<(), DefinitionError> {
        if let Some(old_extra) = old.get(new.len()) {
            return Err(DefinitionError::new(
                span,
                format!("removes the field `{}`", old_extra.name),
            ));
        }

        for (old_field, new_field) in old.iter().zip(new) {
            if old_field.name != new_field.name {
                return Err(DefinitionError::new(
                    new_field.span(),
                    format!(
                        "renames the field `{}` to `{}`",
                        old_field.name, new_field.name
                    ),
                ));
            }

            Self::verify_same_renames(
                old_field.renames.as_deref(),
                new_field.renames.as_deref(),
                &new_field.name,
                new_field.span(),
            )?;

            if old_field.optional != new_field.optional {
                return Err(DefinitionError::new(
                    new_field.span(),
                    format!("changes whether `{}` is optional", new_field.name),
                ));
            }

            if old_field.flatten != new_field.flatten {
                return Err(DefinitionError::new(
                    new_field.span(),
                    format!("changes whether `{}` is flattened", new_field.name),
                ));
            }

            let what = format!("`{}`", new_field.name);

            self.compare_types(&old_field.ty, &new_field.ty, mode, new_field.span(), &what)?;
            if self.older.resolve_default(old_field) != self.newer.resolve_default(new_field) {
                return Err(DefinitionError::new(
                    new_field.span(),
                    format!("changes the default of `{}`", new_field.name),
                ));
            }

            let since = self.old_additions.resolve_field_minor(old_field);

            self.additions.set_field(new_field.id, since);
        }

        for new_extra in new.iter().skip(old.len()) {
            if mode == ComparisonMode::Exact {
                return Err(self.reject_addition(new_extra.span(), &new_extra.name));
            }

            if !(new_extra.optional || new_extra.default.is_some()) || new_extra.flatten {
                return Err(DefinitionError::new(
                    new_extra.span(),
                    format!(
                        "adds the field `{}` without making it optional or giving it a default; a minor version may only add fields that older peers can omit",
                        new_extra.name
                    ),
                ));
            }

            self.additions.set_field(new_extra.id, self.minor);
        }

        Ok(())
    }

    fn compare_variants(
        &mut self,
        old: &[Variant],
        new: &[Variant],
        mode: ComparisonMode,
        span: Span,
    ) -> Result<(), DefinitionError> {
        if let Some(old_extra) = old.get(new.len()) {
            return Err(DefinitionError::new(
                span,
                format!("removes the variant `{}`", old_extra.name),
            ));
        }

        for (old_variant, new_variant) in old.iter().zip(new) {
            let span = new_variant.span();

            if old_variant.name != new_variant.name {
                return Err(DefinitionError::new(
                    span,
                    format!(
                        "renames the variant `{}` to `{}`",
                        old_variant.name, new_variant.name
                    ),
                ));
            }

            Self::verify_same_renames(
                old_variant.renames.as_deref(),
                new_variant.renames.as_deref(),
                &new_variant.name,
                span,
            )?;

            match (&old_variant.payload, &new_variant.payload) {
                (Payload::Unit, Payload::Unit) => {}
                (Payload::Value(old_value), Payload::Value(new_value)) => {
                    let what = format!("`{}`", new_variant.name);

                    self.compare_types(old_value, new_value, mode, span, &what)?;
                }
                (Payload::Fields(old_fields), Payload::Fields(new_fields)) => {
                    self.compare_fields(old_fields, new_fields, mode, span)?;
                }
                _ => {
                    return Err(DefinitionError::new(
                        span,
                        format!("changes what `{}` carries", new_variant.name),
                    ));
                }
            }

            let since = self.old_additions.resolve_variant_minor(old_variant);

            self.additions.set_variant(new_variant.id, since);
        }

        for new_extra in new.iter().skip(old.len()) {
            if mode == ComparisonMode::Exact {
                return Err(self.reject_addition(new_extra.span(), &new_extra.name));
            }

            self.additions.set_variant(new_extra.id, self.minor);
        }

        Ok(())
    }

    fn compare_members(
        &mut self,
        old: &[Member],
        new: &[Member],
        mode: ComparisonMode,
        span: Span,
    ) -> Result<(), DefinitionError> {
        if let Some(old_extra) = old.get(new.len()) {
            return Err(DefinitionError::new(
                span,
                format!("removes the member `{}`", old_extra.name),
            ));
        }

        for (index, (old_member, new_member)) in (0..).zip(old.iter().zip(new)) {
            if old_member.name != new_member.name {
                return Err(DefinitionError::new(
                    new_member.span(),
                    format!(
                        "renames the member `{}` to `{}`",
                        old_member.name, new_member.name
                    ),
                ));
            }

            Self::verify_same_renames(
                old_member.renames.as_deref(),
                new_member.renames.as_deref(),
                &new_member.name,
                new_member.span(),
            )?;

            if old_member.value.unwrap_or(index) != new_member.value.unwrap_or(index) {
                return Err(DefinitionError::new(
                    new_member.span(),
                    format!("changes the value of `{}`", new_member.name),
                ));
            }

            let since = self.old_additions.resolve_member_minor(old_member);

            self.additions.set_member(new_member.id, since);
        }

        for new_extra in new.iter().skip(old.len()) {
            if mode == ComparisonMode::Exact {
                return Err(self.reject_addition(new_extra.span(), &new_extra.name));
            }

            self.additions.set_member(new_extra.id, self.minor);
        }

        Ok(())
    }

    fn reject_addition(&self, span: Span, name: &str) -> DefinitionError {
        DefinitionError::new(span, format!("adds `{name}` to {}", self.exact_description))
    }

    fn find_old_index(&self, name: &str) -> Option<usize> {
        self.older
            .types()
            .iter()
            .position(|declaration| declaration.name == name)
    }

    fn new_index(&self, name: &str) -> Option<usize> {
        self.newer
            .types()
            .iter()
            .position(|declaration| declaration.name == name)
    }
}
