/// A record key as the text a `ValueRef::Record` entry has: a string as itself, an enumeration member as its text: its name, or its kebab-case name when
/// the enumeration is tagged `@kebab_case`.
pub trait RecordKey {
    fn as_key(&self) -> &str;
}

impl RecordKey for String {
    fn as_key(&self) -> &str {
        self
    }
}

impl RecordKey for &str {
    fn as_key(&self) -> &str {
        self
    }
}
