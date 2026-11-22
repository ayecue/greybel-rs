use typedef_schema::{TypeDeclaration, Variant};

use crate::syntax::code::CsCode;

/// What a codec, such as typecast's binary codec, adds to the declaration of each type. Each method writes its members
/// after the type's own, starting each member with an empty line.
pub trait CsCodec {
    fn write_struct_members(&self, code: &mut CsCode, declaration: &TypeDeclaration);

    /// Members of a union's abstract class, before the classes of its variants.
    fn write_union_members(&self, code: &mut CsCode, declaration: &TypeDeclaration);

    fn write_variant_members(&self, code: &mut CsCode, union: &TypeDeclaration, variant: &Variant);

    /// Members of the static class of an enumeration, after its `EnumType`.
    fn write_enumeration_members(&self, code: &mut CsCode, declaration: &TypeDeclaration);
}
