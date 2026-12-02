use typecast_binary_layout::FlagWidth;
use typecast_binary_layout_cs::BinaryLayoutCodec;

/// The termbase codec of .NET's `Typecast.Termbase`: flags in 15-bit units, one character each.
pub struct Termbase;

impl Termbase {
    pub const FLAG_WIDTH: FlagWidth = FlagWidth::new(15);
}

impl BinaryLayoutCodec for Termbase {
    fn error_path(&self) -> &'static str {
        "Typecast.Binary.Errors"
    }

    fn reader_path(&self) -> &'static str {
        "Typecast.Termbase.Read.TermbaseReader"
    }

    fn writer_path(&self) -> &'static str {
        "Typecast.Termbase.Write.TermbaseWriter"
    }

    fn flag_width(&self) -> FlagWidth {
        Self::FLAG_WIDTH
    }

    fn format_flags_write(&self, flags: Option<&str>) -> String {
        match flags {
            Some(flags) => format!("writer.WriteFlags((ushort)({flags}));"),
            None => "writer.WriteFlags(0);".to_owned(),
        }
    }

    fn format_presence_write(&self, present: bool) -> String {
        format!("writer.WriteBool({present});")
    }
}
