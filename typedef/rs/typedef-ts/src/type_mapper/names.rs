use typedef_schema::Name;

const LOCAL_PREFIX: &str = "field";

/// A field name as the TypeScript names generated classes use for it.
pub trait TsName {
    /// The camelCase getter and `Fields` property.
    fn to_property_name(&self) -> String;

    /// The local a decoded value of the field is read into.
    fn to_local_name(&self) -> String;
}

impl TsName for str {
    fn to_property_name(&self) -> String {
        Name::of_snake(self).to_camel()
    }

    fn to_local_name(&self) -> String {
        format!("{LOCAL_PREFIX}{}", Name::of_snake(self).to_pascal())
    }
}
