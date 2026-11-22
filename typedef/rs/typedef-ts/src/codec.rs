use oxc_ast::ast::{ClassElement, Statement};
use typedef_schema::{TypeDeclaration, Variant};

/// What a codec, such as typecast's binary codec, adds to the declaration of each type.
pub trait TsCodec<'a> {
    /// Members of a struct's class, after its getters.
    fn generate_struct_members(&self, declaration: &TypeDeclaration) -> Vec<ClassElement<'a>>;

    /// Members of a union's abstract class, after its tags.
    fn generate_union_members(&self, declaration: &TypeDeclaration) -> Vec<ClassElement<'a>>;

    /// Members of the class of `union`'s variant `variant`, after its getters.
    fn generate_variant_members(
        &self,
        union: &TypeDeclaration,
        variant: &Variant,
    ) -> Vec<ClassElement<'a>>;

    /// Functions of an enumeration's namespace, before its tag tables.
    fn generate_enumeration_functions(&self, declaration: &TypeDeclaration) -> Vec<Statement<'a>>;
}
