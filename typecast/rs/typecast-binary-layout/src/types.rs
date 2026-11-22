use typedef_schema::{
    AdditionTable, Member, Payload, Schema, TypeDeclaration, TypeKind, TypeShape, Variant,
};

use super::FieldsPlan;

#[derive(Debug, Clone, PartialEq)]
pub struct TypePlan<'d> {
    pub declaration: &'d TypeDeclaration,
    pub content: TypeContent<'d>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeContent<'d> {
    Struct(FieldsPlan<'d>),
    Union(Vec<VariantPlan<'d>>),
    Enumeration(Vec<MemberPlan<'d>>),
}

/// Binary layout of a union variant.
#[derive(Debug, Clone, PartialEq)]
pub struct VariantPlan<'d> {
    pub variant: &'d Variant,
    /// Index written for the variant.
    pub index: u32,
    /// Introducing minor version. Older writers cannot encode this variant.
    pub since: u16,
    pub payload: PayloadPlan<'d>,
}

/// Binary layout of a union variant's payload.
#[derive(Debug, Clone, PartialEq)]
pub enum PayloadPlan<'d> {
    Unit,
    Value(TypeShape<'d>),
    Fields(FieldsPlan<'d>),
}

/// Binary layout of an enumeration member.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberPlan<'d> {
    pub member: &'d Member,
    /// Number written for the member.
    pub value: u32,
    /// Introducing minor version. Older writers cannot encode this member.
    pub since: u16,
}

impl<'d> TypePlan<'d> {
    pub(crate) fn of(
        schema: &'d Schema,
        additions: &AdditionTable,
        declaration: &'d TypeDeclaration,
    ) -> Self {
        let content = match &declaration.kind {
            TypeKind::Struct { .. } => TypeContent::Struct(FieldsPlan::of(
                schema,
                additions,
                &schema.resolve_struct_fields(declaration),
            )),
            TypeKind::Union(variants) => TypeContent::Union(
                (0..)
                    .zip(variants)
                    .map(|(index, variant)| VariantPlan {
                        variant,
                        index,
                        since: additions.resolve_variant_minor(variant),
                        payload: match &variant.payload {
                            Payload::Unit => PayloadPlan::Unit,
                            Payload::Value(ty) => PayloadPlan::Value(schema.resolve_shape(ty)),
                            Payload::Fields(fields) => PayloadPlan::Fields(FieldsPlan::of(
                                schema,
                                additions,
                                &fields.iter().collect::<Vec<_>>(),
                            )),
                        },
                    })
                    .collect(),
            ),
            TypeKind::Enumeration(members) => TypeContent::Enumeration(
                Member::resolve_values(members)
                    .map(|(value, member)| MemberPlan {
                        member,
                        value,
                        since: additions.resolve_member_minor(member),
                    })
                    .collect(),
            ),
        };

        Self {
            declaration,
            content,
        }
    }

    #[must_use]
    pub fn name(&self) -> &'d str {
        &self.declaration.name
    }
}
