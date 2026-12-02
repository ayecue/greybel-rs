use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use typecast_binary_layout::FlagWidth;
use typecast_binary_layout_rs::BinaryLayoutCodec;

/// The binary codec of `typecast-binary`: flags in bytes.
pub struct Binary;

impl BinaryLayoutCodec for Binary {
    fn crate_path(&self) -> TokenStream2 {
        quote!(::typecast_binary)
    }

    fn codec_path(&self) -> TokenStream2 {
        quote!(::typecast_binary::Binary)
    }

    fn reader_path(&self) -> TokenStream2 {
        quote!(::typecast_binary::BinaryReader)
    }

    fn writer_path(&self) -> TokenStream2 {
        quote!(::typecast_binary::BinaryWriter)
    }

    fn flag_width(&self) -> FlagWidth {
        FlagWidth::BYTE
    }

    fn generate_flag_units(&self, count: usize) -> TokenStream2 {
        quote!(let mut flags = [0_u8; #count];)
    }

    fn generate_flag_mask(&self, mask: u16) -> TokenStream2 {
        let mask = u8::try_from(mask).expect("binary flags are bytes");

        quote!(#mask)
    }

    fn generate_flags_write(&self) -> TokenStream2 {
        quote!(writer.write_raw(&flags);)
    }
}
