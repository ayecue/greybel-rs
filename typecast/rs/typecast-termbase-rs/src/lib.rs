use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use typecast_binary_layout::FlagWidth;
use typecast_binary_layout_rs::BinaryLayoutCodec;

/// The termbase codec of `typecast-termbase`: flags in 15-bit units, one character each.
pub struct Termbase;

impl Termbase {
    pub const FLAG_WIDTH: FlagWidth = FlagWidth::new(15);
}

impl BinaryLayoutCodec for Termbase {
    fn crate_path(&self) -> TokenStream2 {
        quote!(::typecast_termbase)
    }

    fn codec_path(&self) -> TokenStream2 {
        quote!(::typecast_termbase::Termbase)
    }

    fn reader_path(&self) -> TokenStream2 {
        quote!(::typecast_termbase::TermbaseReader)
    }

    fn writer_path(&self) -> TokenStream2 {
        quote!(::typecast_termbase::TermbaseWriter)
    }

    fn flag_width(&self) -> FlagWidth {
        Self::FLAG_WIDTH
    }

    fn generate_flag_units(&self, count: usize) -> TokenStream2 {
        quote!(let mut flags = [0_u16; #count];)
    }

    fn generate_flag_mask(&self, mask: u16) -> TokenStream2 {
        quote!(#mask)
    }

    fn generate_flags_write(&self) -> TokenStream2 {
        quote!(writer.write_flags(&flags);)
    }
}
