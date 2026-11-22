mod conversion;
mod direction;

use std::collections::{BTreeMap, HashSet, VecDeque};

pub use conversion::{FieldAlignment, TypeConversion};
pub use direction::{Direction, Rewrite};

use crate::error::DefinitionError;
use crate::model::{
    Field, Member, Payload, Renamable, Schema, TypeDeclaration, TypeKind, TypeShape, Variant,
};

/// How the values of two consecutive majors' schemas convert: items pair up by name, or by the `renames` of the newer
/// item, and a conversion is automatic when everything it converts pairs up.
#[derive(Debug, Clone, Copy)]
pub struct TypeMigration<'s> {
    older: &'s Schema,
    newer: &'s Schema,
}

impl<'s> TypeMigration<'s> {
    /// # Errors
    ///
    /// Returns an error for a `renames` of the newer schema that names nothing of the older one.
    pub fn new(older: &'s Schema, newer: &'s Schema) -> Result<Self, DefinitionError> {
        let migration = Self { older, newer };

        for declaration in newer.types() {
            match older.find_declaration(declaration.previous_name()) {
                Some(previous) => migration.verify_item_renames(previous, declaration)?,
                None => Self::verify_renames_target(declaration, "type", None::<&TypeDeclaration>)?,
            }
        }

        Ok(migration)
    }

    #[must_use]
    pub fn older(&self) -> &'s Schema {
        self.older
    }

    #[must_use]
    pub fn newer(&self) -> &'s Schema {
        self.newer
    }

    /// The schema values of `direction` convert from.
    #[must_use]
    pub fn resolve_source(&self, direction: Direction) -> &'s Schema {
        if direction.is_from_newer() {
            self.newer
        } else {
            self.older
        }
    }

    /// The schema values of `direction` convert to.
    #[must_use]
    pub fn resolve_target(&self, direction: Direction) -> &'s Schema {
        self.resolve_source(direction.reverse())
    }

    /// The item of `targets` that `item` converts to in `direction`.
    pub fn find_pair<'t, T: Renamable>(
        direction: Direction,
        item: &T,
        targets: &'t [T],
    ) -> Option<&'t T> {
        Self::find_pair_of(direction, item, targets.iter())
    }

    fn find_pair_of<'t, T: Renamable + 't>(
        direction: Direction,
        item: &impl Renamable,
        mut targets: impl Iterator<Item = &'t T>,
    ) -> Option<&'t T> {
        match direction {
            Direction::Up => targets.find(|target| target.previous_name() == item.name()),
            Direction::Down => targets.find(|target| target.name() == item.previous_name()),
        }
    }

    /// The declaration of the target schema the source type `name` converts to.
    #[must_use]
    pub fn find_counterpart(
        &self,
        direction: Direction,
        name: &str,
    ) -> Option<&'s TypeDeclaration> {
        let source = self.resolve_source(direction).find_declaration(name)?;

        Self::find_pair_of(
            direction,
            source,
            self.resolve_target(direction).types().iter(),
        )
    }

    /// Whether values of `from` convert to `to` without code of their own: the shapes match, and declared types are
    /// counterparts, whose conversions are each their own.
    #[must_use]
    pub fn is_convertible(
        &self,
        direction: Direction,
        from: &TypeShape<'_>,
        to: &TypeShape<'_>,
    ) -> bool {
        match (from, to) {
            (TypeShape::Bool, TypeShape::Bool)
            | (TypeShape::Char, TypeShape::Char)
            | (TypeShape::String(_), TypeShape::String(_))
            | (TypeShape::Bytes(_), TypeShape::Bytes(_)) => true,
            (TypeShape::Number(from, _), TypeShape::Number(to, _)) => from == to,
            (TypeShape::List(from, _), TypeShape::List(to, _))
            | (TypeShape::Nullable(from), TypeShape::Nullable(to)) => {
                self.is_convertible(direction, from, to)
            }
            (
                TypeShape::Record {
                    key: from_key,
                    value: from,
                    ..
                },
                TypeShape::Record {
                    key: to_key,
                    value: to,
                    ..
                },
            ) => {
                self.is_convertible(direction, from_key, to_key)
                    && self.is_convertible(direction, from, to)
            }
            (TypeShape::Struct(from), TypeShape::Struct(to))
            | (TypeShape::Union(from), TypeShape::Union(to))
            | (TypeShape::Enumeration(from), TypeShape::Enumeration(to)) => self
                .find_counterpart(direction, from)
                .is_some_and(|counterpart| counterpart.name == *to),
            _ => false,
        }
    }

    /// Whether `from` converts to its counterpart `to` without code of its own: every field, variant or member pairs
    /// up with one of `to` whose value converts.
    #[must_use]
    pub fn is_automatic(
        &self,
        direction: Direction,
        from: &TypeDeclaration,
        to: &TypeDeclaration,
    ) -> bool {
        let (source, target) = (
            self.resolve_source(direction),
            self.resolve_target(direction),
        );

        match (&from.kind, &to.kind) {
            (TypeKind::Struct { .. }, TypeKind::Struct { .. }) => self.is_convertible_fields(
                direction,
                &source.resolve_struct_fields(from),
                &target.resolve_struct_fields(to),
            ),
            (TypeKind::Union(from_variants), TypeKind::Union(to_variants)) => {
                from_variants.iter().all(|variant| {
                    Self::find_pair(direction, variant, to_variants)
                        .is_some_and(|pair| self.is_convertible_payload(direction, variant, pair))
                })
            }
            (TypeKind::Enumeration(from_members), TypeKind::Enumeration(to_members)) => {
                from_members
                    .iter()
                    .all(|member| Self::find_pair(direction, member, to_members).is_some())
            }
            _ => false,
        }
    }

    /// Whether the payload of the source variant `from` converts to that of the target variant `to`.
    #[must_use]
    pub fn is_convertible_payload(
        &self,
        direction: Direction,
        from: &Variant,
        to: &Variant,
    ) -> bool {
        let (source, target) = (
            self.resolve_source(direction),
            self.resolve_target(direction),
        );

        match (&from.payload, &to.payload) {
            (Payload::Unit, Payload::Unit) => true,
            (Payload::Value(from), Payload::Value(to)) => self.is_convertible(
                direction,
                &source.resolve_shape(from),
                &target.resolve_shape(to),
            ),
            (Payload::Fields(from), Payload::Fields(to)) => self.is_convertible_fields(
                direction,
                &from.iter().collect::<Vec<_>>(),
                &to.iter().collect::<Vec<_>>(),
            ),
            _ => false,
        }
    }

    /// Pairs the source fields `from` with the target fields `to`.
    #[must_use]
    pub fn pair_fields<'f>(
        direction: Direction,
        from: &[&'f Field],
        to: &[&'f Field],
    ) -> FieldAlignment<'f> {
        let mut alignment = FieldAlignment::default();

        for &field in from {
            match Self::find_pair_of(direction, field, to.iter().copied()) {
                Some(pair) => alignment.pairs.push((field, pair)),
                None => alignment.source_only.push(field),
            }
        }

        alignment.target_only = to
            .iter()
            .copied()
            .filter(|field| {
                !alignment
                    .pairs
                    .iter()
                    .any(|(_, pair)| std::ptr::eq(*pair, *field))
            })
            .collect();

        alignment
    }

    /// Whether the source fields `from` convert to the target fields `to`: paired fields agree on being optional and
    /// flattened and their values convert, and each field without a pair is optional or has a default.
    #[must_use]
    pub fn is_convertible_fields(
        &self,
        direction: Direction,
        from: &[&Field],
        to: &[&Field],
    ) -> bool {
        let (source, target) = (
            self.resolve_source(direction),
            self.resolve_target(direction),
        );
        let alignment = Self::pair_fields(direction, from, to);
        let is_omittable = |field: &&Field| field.optional || field.default.is_some();

        alignment.target_only.iter().all(is_omittable)
            && alignment.source_only.iter().all(is_omittable)
            && alignment.pairs.iter().all(|(from, to)| {
                from.optional == to.optional
                    && from.flatten == to.flatten
                    && self.is_convertible(
                        direction,
                        &source.resolve_shape(&from.ty),
                        &target.resolve_shape(&to.ty),
                    )
            })
    }

    /// The conversions of the declared types that converting values of each of `roots` uses, in `direction`: those
    /// of the declared types in them, and of the types in those that convert automatically.
    #[must_use]
    pub fn resolve_conversions<'r>(
        &self,
        direction: Direction,
        roots: impl IntoIterator<Item = (&'r TypeShape<'r>, &'r TypeShape<'r>)>,
    ) -> Vec<TypeConversion<'s>> {
        let mut queue = VecDeque::new();

        for (from, to) in roots {
            Self::collect_type_pairs(from, to, &mut queue);
        }

        let mut conversions = BTreeMap::new();

        while let Some((from, to)) = queue.pop_front() {
            if conversions.contains_key(&from) {
                continue;
            }

            let Some(counterpart) = self.find_counterpart(direction, &from) else {
                continue;
            };

            if counterpart.name != to {
                continue;
            }

            let declaration = self
                .resolve_source(direction)
                .find_declaration(&from)
                .expect("the source schema declares a type with a counterpart");
            let automatic = self.is_automatic(direction, declaration, counterpart);

            if automatic {
                self.collect_contents(direction, declaration, counterpart, &mut queue);
            }

            conversions.insert(
                from,
                TypeConversion {
                    direction,
                    from: declaration,
                    to: counterpart,
                    automatic,
                },
            );
        }

        let mut conversions: Vec<_> = conversions.into_values().collect();

        conversions.sort_by(|left, right| left.newer().name.cmp(&right.newer().name));

        conversions
    }

    /// The conversions of every type of the source schema that has a counterpart, in `direction`.
    #[must_use]
    pub fn resolve_all_conversions(&self, direction: Direction) -> Vec<TypeConversion<'s>> {
        let shapes: Vec<_> = self
            .resolve_source(direction)
            .types()
            .iter()
            .filter_map(|declaration| {
                let counterpart = self.find_counterpart(direction, &declaration.name)?;

                Some((
                    Self::to_declared_shape(declaration),
                    Self::to_declared_shape(counterpart),
                ))
            })
            .collect();

        self.resolve_conversions(direction, shapes.iter().map(|(from, to)| (from, to)))
    }

    /// Whether the older shape `older` and the newer `newer` are the same type: the same names, fields, variants and
    /// members in the same order, which values in one major's format can be read with in the other's.
    #[must_use]
    pub fn is_identical(&self, older: &TypeShape<'_>, newer: &TypeShape<'_>) -> bool {
        self.is_identical_in(older, newer, &mut HashSet::new())
    }

    fn is_identical_in(
        &self,
        older: &TypeShape<'_>,
        newer: &TypeShape<'_>,
        trail: &mut HashSet<String>,
    ) -> bool {
        match (older, newer) {
            (TypeShape::List(older, _), TypeShape::List(newer, _))
            | (TypeShape::Nullable(older), TypeShape::Nullable(newer)) => {
                self.is_identical_in(older, newer, trail)
            }
            (
                TypeShape::Record {
                    key: older_key,
                    value: older,
                    ..
                },
                TypeShape::Record {
                    key: newer_key,
                    value: newer,
                    ..
                },
            ) => {
                self.is_identical_in(older_key, newer_key, trail)
                    && self.is_identical_in(older, newer, trail)
            }
            (TypeShape::Struct(older), TypeShape::Struct(newer))
            | (TypeShape::Union(older), TypeShape::Union(newer))
            | (TypeShape::Enumeration(older), TypeShape::Enumeration(newer)) => {
                if older != newer {
                    return false;
                }

                if !trail.insert((*older).to_owned()) {
                    return true;
                }

                match (
                    self.older.find_declaration(older),
                    self.newer.find_declaration(newer),
                ) {
                    (Some(older), Some(newer)) => {
                        self.is_identical_declaration(older, newer, trail)
                    }
                    _ => false,
                }
            }
            (older, newer) => self.is_convertible(Direction::Up, older, newer),
        }
    }

    fn is_identical_declaration(
        &self,
        older: &TypeDeclaration,
        newer: &TypeDeclaration,
        trail: &mut HashSet<String>,
    ) -> bool {
        match (&older.kind, &newer.kind) {
            (TypeKind::Struct { .. }, TypeKind::Struct { .. }) => self.is_identical_fields(
                &self.older.resolve_struct_fields(older),
                &self.newer.resolve_struct_fields(newer),
                trail,
            ),
            (TypeKind::Union(older), TypeKind::Union(newer)) => {
                older.len() == newer.len()
                    && older.iter().zip(newer).all(|(older, newer)| {
                        older.name == newer.name
                            && match (&older.payload, &newer.payload) {
                                (Payload::Unit, Payload::Unit) => true,
                                (Payload::Value(older), Payload::Value(newer)) => self
                                    .is_identical_in(
                                        &self.older.resolve_shape(older),
                                        &self.newer.resolve_shape(newer),
                                        trail,
                                    ),
                                (Payload::Fields(older), Payload::Fields(newer)) => self
                                    .is_identical_fields(
                                        &older.iter().collect::<Vec<_>>(),
                                        &newer.iter().collect::<Vec<_>>(),
                                        trail,
                                    ),
                                _ => false,
                            }
                    })
            }
            (TypeKind::Enumeration(older), TypeKind::Enumeration(newer)) => {
                older.len() == newer.len()
                    && Member::resolve_values(older)
                        .zip(Member::resolve_values(newer))
                        .all(|((older_value, older), (newer_value, newer))| {
                            older.name == newer.name && older_value == newer_value
                        })
            }
            _ => false,
        }
    }

    fn is_identical_fields(
        &self,
        older: &[&Field],
        newer: &[&Field],
        trail: &mut HashSet<String>,
    ) -> bool {
        older.len() == newer.len()
            && older.iter().zip(newer).all(|(older, newer)| {
                older.name == newer.name
                    && older.optional == newer.optional
                    && older.flatten == newer.flatten
                    && self.is_identical_in(
                        &self.older.resolve_shape(&older.ty),
                        &self.newer.resolve_shape(&newer.ty),
                        trail,
                    )
            })
    }

    fn to_declared_shape(declaration: &TypeDeclaration) -> TypeShape<'_> {
        match declaration.kind {
            TypeKind::Struct { .. } => TypeShape::Struct(&declaration.name),
            TypeKind::Union(_) => TypeShape::Union(&declaration.name),
            TypeKind::Enumeration(_) => TypeShape::Enumeration(&declaration.name),
        }
    }

    fn collect_type_pairs(
        from: &TypeShape<'_>,
        to: &TypeShape<'_>,
        queue: &mut VecDeque<(String, String)>,
    ) {
        match (from, to) {
            (TypeShape::List(from, _), TypeShape::List(to, _))
            | (TypeShape::Nullable(from), TypeShape::Nullable(to)) => {
                Self::collect_type_pairs(from, to, queue);
            }
            (
                TypeShape::Record {
                    key: from_key,
                    value: from,
                    ..
                },
                TypeShape::Record {
                    key: to_key,
                    value: to,
                    ..
                },
            ) => {
                Self::collect_type_pairs(from_key, to_key, queue);
                Self::collect_type_pairs(from, to, queue);
            }
            (from, to) => {
                if let (Some(from), Some(to)) = (from.declared_name(), to.declared_name()) {
                    queue.push_back((from.to_owned(), to.to_owned()));
                }
            }
        }
    }

    fn collect_contents(
        &self,
        direction: Direction,
        from: &TypeDeclaration,
        to: &TypeDeclaration,
        queue: &mut VecDeque<(String, String)>,
    ) {
        let (source, target) = (
            self.resolve_source(direction),
            self.resolve_target(direction),
        );

        match (&from.kind, &to.kind) {
            (TypeKind::Struct { .. }, TypeKind::Struct { .. }) => self.collect_field_pairs(
                direction,
                &source.resolve_struct_fields(from),
                &target.resolve_struct_fields(to),
                queue,
            ),
            (TypeKind::Union(from_variants), TypeKind::Union(to_variants)) => {
                for variant in from_variants {
                    let Some(pair) = Self::find_pair(direction, variant, to_variants) else {
                        continue;
                    };

                    match (&variant.payload, &pair.payload) {
                        (Payload::Value(from), Payload::Value(to)) => Self::collect_type_pairs(
                            &source.resolve_shape(from),
                            &target.resolve_shape(to),
                            queue,
                        ),
                        (Payload::Fields(from), Payload::Fields(to)) => self.collect_field_pairs(
                            direction,
                            &from.iter().collect::<Vec<_>>(),
                            &to.iter().collect::<Vec<_>>(),
                            queue,
                        ),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    fn collect_field_pairs(
        &self,
        direction: Direction,
        from: &[&Field],
        to: &[&Field],
        queue: &mut VecDeque<(String, String)>,
    ) {
        let (source, target) = (
            self.resolve_source(direction),
            self.resolve_target(direction),
        );

        for (from, to) in Self::pair_fields(direction, from, to).pairs {
            Self::collect_type_pairs(
                &source.resolve_shape(&from.ty),
                &target.resolve_shape(&to.ty),
                queue,
            );
        }
    }

    /// Checks that each `renames` of the newer `declaration` and its fields, variants and members names an item of
    /// its counterpart `previous` in the older schema.
    fn verify_item_renames(
        &self,
        previous: &TypeDeclaration,
        declaration: &TypeDeclaration,
    ) -> Result<(), DefinitionError> {
        match (&previous.kind, &declaration.kind) {
            (TypeKind::Struct { .. }, TypeKind::Struct { .. }) => {
                let previous_fields = self.older.resolve_struct_fields(previous);

                for field in self.newer.resolve_struct_fields(declaration) {
                    Self::verify_renames_target(
                        field,
                        "field",
                        Self::find_pair(Direction::Down, &field, &previous_fields),
                    )?;
                }
            }
            (TypeKind::Union(previous_variants), TypeKind::Union(variants)) => {
                for variant in variants {
                    let pair = Self::find_pair(Direction::Down, variant, previous_variants);

                    Self::verify_renames_target(variant, "variant", pair)?;

                    if let (Some(Payload::Fields(previous_fields)), Payload::Fields(fields)) =
                        (pair.map(|pair| &pair.payload), &variant.payload)
                    {
                        for field in fields {
                            Self::verify_renames_target(
                                field,
                                "field",
                                Self::find_pair(Direction::Down, field, previous_fields),
                            )?;
                        }
                    }
                }
            }
            (TypeKind::Enumeration(previous_members), TypeKind::Enumeration(members)) => {
                for member in members {
                    Self::verify_renames_target(
                        member,
                        "member",
                        Self::find_pair(Direction::Down, member, previous_members),
                    )?;
                }
            }
            _ => {}
        }

        Ok(())
    }

    fn verify_renames_target(
        item: &impl Renamable,
        kind: &str,
        pair: Option<impl Renamable>,
    ) -> Result<(), DefinitionError> {
        match (item.renames(), pair) {
            (Some(renames), None) => Err(DefinitionError::new(
                item.span(),
                format!(
                    "`{}` renames the {kind} `{renames}`, which the previous major doesn't declare",
                    item.name()
                ),
            )),
            _ => Ok(()),
        }
    }
}
