use typecast_binary_layout::FlagWidth;

/// A codec that writes the binary layout, by the C# types and errors its generated code names and the flag units it
/// packs presence and Boolean bits into: the binary codec, or the termbase codec.
pub trait BinaryLayoutCodec {
    /// The namespace of `EncodeException` and `EncodeFailure`.
    fn error_path(&self) -> &'static str;

    fn reader_path(&self) -> &'static str;

    fn writer_path(&self) -> &'static str;

    /// The flag width of the layouts this codec's code is generated from.
    fn flag_width(&self) -> FlagWidth;

    /// The statement writing one flag unit with `writer`: `flags` is the expression of its set bits, or `None` when
    /// no field has a bit in the unit.
    fn format_flags_write(&self, flags: Option<&str>) -> String;

    /// The statement writing with `writer` whether a nullable value follows.
    fn format_presence_write(&self, present: bool) -> String;

    fn reader_parameter(&self) -> String {
        format!("global::{} reader", self.reader_path())
    }

    fn writer_parameter(&self) -> String {
        format!("global::{} writer", self.writer_path())
    }
}
