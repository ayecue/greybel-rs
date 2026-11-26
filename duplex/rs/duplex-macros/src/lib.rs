mod generate;
mod input;

use duplex_protocol::Definition;
use proc_macro::TokenStream;
use syn::parse_macro_input;

use crate::generate::Generator;
use crate::input::{MigrationInput, ProtocolInput, TypesInput};

#[proc_macro]
pub fn include_protocol(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as ProtocolInput);

    Generator::expand(&input.folder, input.major, &input.imports, |generator| {
        generator.generate_protocol(input.role, input.types.as_ref())
    })
}

#[proc_macro]
pub fn include_types(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as TypesInput);

    Generator::expand(&input.folder, input.major, &input.imports, |generator| {
        Ok(generator.with_core(input.core.as_ref()).generate_types())
    })
}

#[proc_macro]
pub fn include_migration(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as MigrationInput);

    input
        .folder
        .load::<Definition>()
        .and_then(|folder| {
            let older_definition = folder.find_major(input.from_major)?;
            let newer_definition = folder.find_major(input.from_major + 1)?;

            Generator::new(&folder, newer_definition, &input.imports)?.generate_migration(
                older_definition,
                &input.older_module,
                &input.newer_module,
            )
        })
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
