use typecast_binary_layout::{FieldsPlan, PayloadPlan, TypeContent};
use typedef_schema::TypeShape;

use super::BinaryTypeMapper;

impl BinaryTypeMapper<'_> {
    /// Whether a message with `fields` borrows its strings and lists as `Cow`s.
    pub fn borrows(fields: &FieldsPlan<'_>) -> bool {
        fields.fields().any(|field| {
            matches!(
                field.ty.non_null(),
                TypeShape::String(_) | TypeShape::List(..)
            )
        })
    }

    /// Returns whether `ty` has no strings, bytes, or records and can decode without borrowing input.
    pub fn is_plain(&self, ty: &TypeShape<'_>) -> bool {
        match ty {
            TypeShape::Bool | TypeShape::Char | TypeShape::Number(..) => true,
            TypeShape::String(_) | TypeShape::Bytes(_) | TypeShape::Record { .. } => false,
            TypeShape::List(inner, _) | TypeShape::Nullable(inner) => self.is_plain(inner),
            TypeShape::Struct(name) | TypeShape::Union(name) | TypeShape::Enumeration(name) => {
                self.is_plain_declaration(name)
            }
        }
    }

    pub fn is_plain_body(&self, fields: &FieldsPlan<'_>) -> bool {
        fields.fields().all(|field| self.is_plain(&field.ty))
    }

    pub fn is_plain_content(&self, content: &TypeContent<'_>) -> bool {
        match content {
            TypeContent::Struct(fields) => self.is_plain_body(fields),
            TypeContent::Union(variants) => variants.iter().all(|variant| match &variant.payload {
                PayloadPlan::Unit => true,
                PayloadPlan::Value(ty) => self.is_plain(ty),
                PayloadPlan::Fields(fields) => self.is_plain_body(fields),
            }),
            TypeContent::Enumeration(_) => true,
        }
    }

    /// Whether the declaration `name` is plain; a declaration that contains itself is plain where it recurs.
    fn is_plain_declaration(&self, name: &str) -> bool {
        let Some(plan) = self.layout.find_type(name) else {
            return false;
        };

        if !self.path_names.borrow_mut().insert(plan.name()) {
            return true;
        }

        let passes = self.is_plain_content(&plan.content);

        self.path_names.borrow_mut().remove(plan.name());

        passes
    }
}
