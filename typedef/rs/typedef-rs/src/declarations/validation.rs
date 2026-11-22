use proc_macro2::{Literal, TokenStream};
use quote::{format_ident, quote};
use syn::Ident;
use typedef_schema::{Field, Length, PatternTable, RequirementTable, Schema, TypeShape, Value};

/// The validation of a schema's values: the pattern tables of its strings, the `Validation` of each type reference,
/// and the checks of fields against them.
pub struct RustValidation<'s> {
    schema: &'s Schema,
    requirements: &'s RequirementTable<'s>,
}

impl<'s> RustValidation<'s> {
    #[must_use]
    pub fn new(schema: &'s Schema, requirements: &'s RequirementTable<'s>) -> Self {
        Self {
            schema,
            requirements,
        }
    }

    #[must_use]
    pub fn requirements(&self) -> &'s RequirementTable<'s> {
        self.requirements
    }

    #[must_use]
    pub fn generate_pattern_tables(&self) -> TokenStream {
        let patterns = self
            .requirements
            .patterns()
            .iter()
            .enumerate()
            .map(|(index, source)| {
                let table =
                    PatternTable::compile(source).expect("the constraints compile every pattern");
                let ident = Self::format_pattern_ident(index);
                let PatternTable {
                    classes,
                    start,
                    base,
                    next,
                    owner,
                    acceptance,
                } = table;

                quote! {
                    #[doc(hidden)]
                    static #ident: ::typedef_core::Pattern = ::typedef_core::Pattern {
                        classes: [#(#classes),*],
                        start: #start,
                        base: &[#(#base),*],
                        next: &[#(#next),*],
                        owner: &[#(#owner),*],
                        acceptance: &[#(#acceptance),*],
                    };
                }
            });

        quote! { #(#patterns)* }
    }

    #[must_use]
    pub fn requires(&self, shape: &TypeShape<'_>) -> bool {
        self.requirements.requires(shape)
    }

    #[must_use]
    pub fn generate_validation(&self, shape: &TypeShape<'_>) -> TokenStream {
        match shape {
            TypeShape::String(requirements) => {
                let pattern = match &requirements.pattern {
                    Some(pattern) => {
                        let index = self
                            .requirements
                            .find_pattern_index(pattern)
                            .expect("the requirements list every pattern");
                        let ident = Self::format_pattern_ident(index);

                        quote!(::std::option::Option::Some(&#ident))
                    }
                    None => quote!(::std::option::Option::None),
                };

                Self::generate_length_validation(requirements.length, &pattern)
            }
            TypeShape::Bytes(length) => {
                Self::generate_length_validation(*length, &quote!(::std::option::Option::None))
            }
            TypeShape::Number(kind, bounds) if !bounds.is_any() => {
                let (min, max) =
                    Schema::resolve_bounds(*kind, bounds).expect("the constraints verify bounds");

                if kind.is_float() {
                    let bound = |value: Option<Value>, absent: TokenStream| match value {
                        Some(Value::Float(value)) => {
                            let value = Literal::f64_suffixed(value);

                            quote!(#value)
                        }
                        _ => absent,
                    };
                    let (min, max) = (
                        bound(min, quote!(f64::NEG_INFINITY)),
                        bound(max, quote!(f64::INFINITY)),
                    );

                    return quote!(::typedef_core::Validation::Float { min: #min, max: #max });
                }

                let bound = |value: Option<Value>, absent: TokenStream| match value {
                    Some(Value::Integer(value)) => {
                        let value = Literal::i128_suffixed(value);

                        quote!(#value)
                    }
                    _ => absent,
                };
                let (min, max) = (bound(min, quote!(i128::MIN)), bound(max, quote!(i128::MAX)));

                quote!(::typedef_core::Validation::Integer { min: #min, max: #max })
            }
            TypeShape::List(item, length) => {
                Self::generate_items_validation(*length, &self.generate_validation(item))
            }
            TypeShape::Record { key, value, length } => {
                let (min, max) = Self::extract_bounds(*length);
                let (key, value) = (
                    self.generate_validation(key),
                    self.generate_validation(value),
                );

                quote!(::typedef_core::Validation::Entries { min: #min, max: #max, key: &#key, value: &#value })
            }
            TypeShape::Nullable(inner) => self.generate_validation(inner),
            _ => quote!(::typedef_core::Validation::Any),
        }
    }

    /// The `Validation` of a list of `length` whose items have the validation `item`.
    #[must_use]
    pub fn generate_items_validation(length: Length, item: &TokenStream) -> TokenStream {
        let (min, max) = Self::extract_bounds(length);

        quote!(::typedef_core::Validation::Items { min: #min, max: #max, item: &#item })
    }

    /// Generates the validation of `value` of `shape`, reporting the error at field `position` when there is one, or `None`
    /// when `shape` has no requirement.
    #[must_use]
    pub fn generate_value_validation(
        &self,
        value: &TokenStream,
        shape: &TypeShape<'_>,
        position: Option<usize>,
    ) -> Option<TokenStream> {
        if !self.requires(shape) {
            return None;
        }

        let validation = self.generate_validation(shape);
        let prepend_position =
            position.map(|position| quote!(.map_err(|error| error.prepend_position(#position))));

        Some(quote! {{
            const VALIDATION: ::typedef_core::Validation = #validation;
            ::typedef_core::Validatable::validate(#value, &VALIDATION)#prepend_position?;
        }})
    }

    /// Generates the validation of each of `fields` with a requirement, read through `access`.
    #[must_use]
    pub fn generate_field_validations(
        &self,
        fields: &[&'s Field],
        access: impl Fn(&Field) -> TokenStream,
    ) -> TokenStream {
        let validations = fields.iter().enumerate().filter_map(|(position, field)| {
            self.generate_value_validation(
                &access(field),
                &self.schema.resolve_shape(&field.ty),
                Some(position),
            )
        });

        quote! { #(#validations)* }
    }

    fn generate_length_validation(length: Length, pattern: &TokenStream) -> TokenStream {
        let (min, max) = Self::extract_bounds(length);

        quote!(::typedef_core::Validation::Length { min: #min, max: #max, pattern: #pattern })
    }

    fn extract_bounds(length: Length) -> (u32, u32) {
        (length.min, length.max.unwrap_or(u32::MAX))
    }

    fn format_pattern_ident(index: usize) -> Ident {
        format_ident!("__TYPEDEF_PATTERN_{}", index)
    }
}
