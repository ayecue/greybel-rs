use crate::model::{Field, FieldId, Member, MemberId, Variant, VariantId};

/// The minor version that introduced each field, variant and member, with 0 for those of the major's first version.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdditionTable {
    fields: Vec<u16>,
    variants: Vec<u16>,
    members: Vec<u16>,
}

impl AdditionTable {
    /// The additions of a major's first version.
    pub const EMPTY: Self = Self {
        fields: Vec::new(),
        variants: Vec::new(),
        members: Vec::new(),
    };

    #[must_use]
    pub fn resolve_field_minor(&self, field: &Field) -> u16 {
        Self::get(&self.fields, field.id.index())
    }

    #[must_use]
    pub fn resolve_variant_minor(&self, variant: &Variant) -> u16 {
        Self::get(&self.variants, variant.id.index())
    }

    #[must_use]
    pub fn resolve_member_minor(&self, member: &Member) -> u16 {
        Self::get(&self.members, member.id.index())
    }

    pub(crate) fn set_field(&mut self, id: FieldId, minor: u16) {
        Self::set(&mut self.fields, id.index(), minor);
    }

    pub(crate) fn set_variant(&mut self, id: VariantId, minor: u16) {
        Self::set(&mut self.variants, id.index(), minor);
    }

    pub(crate) fn set_member(&mut self, id: MemberId, minor: u16) {
        Self::set(&mut self.members, id.index(), minor);
    }

    fn get(minors: &[u16], index: usize) -> u16 {
        minors.get(index).copied().unwrap_or(0)
    }

    fn set(minors: &mut Vec<u16>, index: usize, minor: u16) {
        if minors.len() <= index {
            minors.resize(index + 1, 0);
        }

        minors[index] = minor;
    }
}
