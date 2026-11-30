use std::collections::HashMap;

use rmcp::model::JsonObject;
use serde_json::{Map, Value};

/// Rewrites the string enums of a tool's input schema to plain `enum` lists inlined where they are used, so a client
/// that validates arguments names the allowed values (`expected inline or saved`) rather than the Rust type
/// (`Expected ImageDetail`). Each value's description moves into the field's description.
pub(crate) struct EnumSchema {
    values: Vec<Value>,
    /// The type's own description, used where the field has none.
    description: Option<String>,
    /// The values' descriptions, such as "`inline`: Returns images inline.".
    value_descriptions: String,
}

impl EnumSchema {
    pub(crate) fn rewrite(schema: &mut JsonObject) {
        let mut enums = HashMap::new();

        if let Some(Value::Object(definitions)) = schema.get_mut("$defs") {
            for (name, definition) in definitions.iter() {
                if let Some(definition) = definition.as_object().and_then(Self::read) {
                    enums.insert(name.clone(), definition);
                }
            }

            definitions.retain(|name, _| !enums.contains_key(name));
        }

        Self::rewrite_object(schema, &enums);

        if schema
            .get("$defs")
            .and_then(Value::as_object)
            .is_some_and(Map::is_empty)
        {
            schema.remove("$defs");
        }
    }

    /// An enum of `oneOf` alternatives that are all string constants.
    fn read(schema: &JsonObject) -> Option<Self> {
        let alternatives = schema.get("oneOf")?.as_array()?;
        let mut values = Vec::new();
        let mut value_descriptions = Vec::new();

        for alternative in alternatives {
            let value = alternative.get("const")?.as_str()?;

            values.push(Value::from(value));

            if let Some(description) = alternative.get("description").and_then(Value::as_str) {
                value_descriptions.push(format!("`{value}`: {description}"));
            }
        }

        (!values.is_empty()).then(|| Self {
            values,
            description: schema
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_owned),
            value_descriptions: value_descriptions.join(" "),
        })
    }

    /// Writes the enum into `schema`, after the field's own description or else the type's.
    fn apply(&self, schema: &mut JsonObject) {
        let description = schema
            .get("description")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| self.description.clone());
        let description = match description {
            Some(description) if self.value_descriptions.is_empty() => description,
            Some(description) => format!("{description} {}", self.value_descriptions),
            None => self.value_descriptions.clone(),
        };

        schema.remove("$ref");
        schema.remove("oneOf");
        schema.insert("type".to_owned(), Value::from("string"));
        schema.insert("enum".to_owned(), Value::Array(self.values.clone()));

        if !description.is_empty() {
            schema.insert("description".to_owned(), Value::from(description));
        }
    }

    fn rewrite_object(schema: &mut JsonObject, enums: &HashMap<String, Self>) {
        let definition_reference = schema
            .get("$ref")
            .and_then(Value::as_str)
            .and_then(|reference| reference.strip_prefix("#/$defs/"))
            .and_then(|name| enums.get(name));

        if let Some(definition) = definition_reference {
            definition.apply(schema);
        } else if let Some(definition) = Self::read(schema) {
            definition.apply(schema);
        }

        for value in schema.values_mut() {
            Self::rewrite_value(value, enums);
        }
    }

    fn rewrite_value(value: &mut Value, enums: &HashMap<String, Self>) {
        match value {
            Value::Object(object) => Self::rewrite_object(object, enums),
            Value::Array(items) => {
                for item in items {
                    Self::rewrite_value(item, enums);
                }
            }
            _ => {}
        }
    }
}
