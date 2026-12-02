use typecast_binary_layout::FlagWidth;
use typecast_binary_layout_cs::BinaryLayoutCodec;

/// The binary codec of .NET's `Typecast.Binary`: flags in bytes.
pub struct Binary;

impl BinaryLayoutCodec for Binary {
    fn error_path(&self) -> &'static str {
        "Typecast.Binary.Errors"
    }

    fn reader_path(&self) -> &'static str {
        "Typecast.Binary.Read.BinaryReader"
    }

    fn writer_path(&self) -> &'static str {
        "Typecast.Binary.Write.BinaryWriter"
    }

    fn flag_width(&self) -> FlagWidth {
        FlagWidth::BYTE
    }

    fn format_flags_write(&self, flags: Option<&str>) -> String {
        match flags {
            Some(flags) => format!("writer.WriteByte((byte)({flags}));"),
            None => "writer.WriteByte(0);".to_owned(),
        }
    }

    fn format_presence_write(&self, present: bool) -> String {
        format!("writer.WriteByte({});", u8::from(present))
    }
}
