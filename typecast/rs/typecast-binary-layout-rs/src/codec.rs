use proc_macro2::TokenStream as TokenStream2;
use typecast_binary_layout::FlagWidth;

pub trait BinaryLayoutCodec {
    fn crate_path(&self) -> TokenStream2;

    fn codec_path(&self) -> TokenStream2;

    fn reader_path(&self) -> TokenStream2;

    fn writer_path(&self) -> TokenStream2;

    fn flag_width(&self) -> FlagWidth;

    fn generate_flag_units(&self, count: usize) -> TokenStream2;

    /// A flag unit's mask, typed as the units of `generate_flag_units`.
    fn generate_flag_mask(&self, mask: u16) -> TokenStream2;

    fn generate_flags_write(&self) -> TokenStream2;
}
