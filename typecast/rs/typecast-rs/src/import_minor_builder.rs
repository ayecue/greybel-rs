use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use typedef_schema::{AdditionTable, ImportMinorTable, Schema, TypeRef};

pub struct RustImportMinorBuilder<'s> {
    table: ImportMinorTable<'s>,
}

impl<'s> RustImportMinorBuilder<'s> {
    #[must_use]
    pub fn new(schema: &'s Schema, additions: &AdditionTable) -> Self {
        Self {
            table: ImportMinorTable::new(schema, additions),
        }
    }

    #[must_use]
    pub fn generate_write(&self, ty: &TypeRef, write: TokenStream2) -> TokenStream2 {
        match self.table.find(ty) {
            None => write,
            Some(minors) => quote! {
                writer.write_at_minor(::typecast_core::ImportMinorMapping(&[#(#minors),*]).resolve(writer.minor()), |writer| {
                    #write
                    ::std::result::Result::Ok(())
                })?;
            },
        }
    }

    #[must_use]
    pub fn generate_read(&self, ty: &TypeRef, read: TokenStream2) -> TokenStream2 {
        match self.table.find(ty) {
            None => read,
            Some(minors) => quote! {
                reader.read_at_minor(::typecast_core::ImportMinorMapping(&[#(#minors),*]).resolve(reader.minor()), |reader| {
                    let value = #read;
                    ::std::result::Result::Ok(value)
                })?
            },
        }
    }
}
