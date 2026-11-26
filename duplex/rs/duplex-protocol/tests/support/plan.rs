use typecast_binary_layout::Bit;

pub const fn create_bit(byte: usize, mask: u8) -> Bit {
    Bit { byte, mask }
}

pub const OLDER_SOURCE: &str = "use core 1.0; protocol P = \"p\" { open Login; client C {} provider D { message Sum { a: u8 } -> u8 } } struct Login { user: string }";
