use typecast_binary_layout::FlagWidth;
use typecast_binary_layout_ts::BinaryLayoutCodec;

pub const WRITER_TYPE: &str = "BinaryWriter";
pub const READER_TYPE: &str = "BinaryReader";

/// The binary codec of the `typecast-binary` package: flags in bytes.
pub struct Binary;

impl BinaryLayoutCodec for Binary {
    fn reader_type(&self) -> &'static str {
        READER_TYPE
    }

    fn writer_type(&self) -> &'static str {
        WRITER_TYPE
    }

    fn flag_width(&self) -> FlagWidth {
        FlagWidth::BYTE
    }

    fn flags_write_method(&self) -> &'static str {
        "writeByte"
    }

    fn presence_write_method(&self) -> &'static str {
        "writeByte"
    }
}
