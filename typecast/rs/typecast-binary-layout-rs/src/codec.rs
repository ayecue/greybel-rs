use proc_macro2::TokenStream as TokenStream2;
use typecast_binary_layout::FlagWidth;

/// A codec that writes the binary layout, by the runtime its generated code names and the flag units it packs
/// presence and Boolean bits into: the binary codec, or the termbase codec.
pub trait BinaryLayoutCodec {
    /// The runtime crate, whose `Error`, `EncodeFailure` and `DecodeFailure` the generated code returns.
    fn crate_path(&self) -> TokenStream2;

    /// The `Codec` the generated `Encode` and `Decode` implementations are for.
    fn codec_path(&self) -> TokenStream2;

    fn reader_path(&self) -> TokenStream2;

    fn writer_path(&self) -> TokenStream2;

    /// The flag width of the layouts this codec's code is generated from.
    fn flag_width(&self) -> FlagWidth;

    /// Declares `flags`, `count` flag units set to 0.
    fn generate_flag_units(&self, count: usize) -> TokenStream2;

    /// A flag unit's mask, typed as the units of `generate_flag_units`.
    fn generate_flag_mask(&self, mask: u16) -> TokenStream2;

    /// Writes the flag units `flags` with `writer`.
    fn generate_flags_write(&self) -> TokenStream2;
}
