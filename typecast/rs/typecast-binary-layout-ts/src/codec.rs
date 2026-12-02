use typecast_binary_layout::FlagWidth;

pub trait BinaryLayoutCodec {
    fn reader_type(&self) -> &'static str;

    fn writer_type(&self) -> &'static str;

    fn flag_width(&self) -> FlagWidth;

    fn flags_write_method(&self) -> &'static str;

    fn presence_write_method(&self) -> &'static str;
}
