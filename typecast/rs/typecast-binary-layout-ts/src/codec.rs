use typecast_binary_layout::FlagWidth;

/// A codec that writes the binary layout, by the TypeScript reader and writer its generated code names and the flag
/// units it packs presence and Boolean bits into.
pub trait BinaryLayoutCodec {
    fn reader_type(&self) -> &'static str;

    fn writer_type(&self) -> &'static str;

    /// The flag width of the layouts this codec's code is generated from.
    fn flag_width(&self) -> FlagWidth;

    /// The writer method of one flag unit.
    fn flags_write_method(&self) -> &'static str;

    /// The writer method of whether a nullable value follows, as 1 or 0.
    fn presence_write_method(&self) -> &'static str;
}
