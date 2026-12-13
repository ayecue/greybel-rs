pub use schema_types::*;
use typecast_core::{Codec, Decode};
use typecast_json::{Json, JsonReader};

use crate::bindings::world_list as schema_types;

impl WorldListEntry {
    pub fn read_json(text: &str) -> Result<Vec<Self>, typecast_json::Error> {
        let mut reader = JsonReader::new(text.as_bytes());
        let entries = Vec::<Self>::decode(&mut reader)?;

        reader.verify_end()?;

        Ok(entries)
    }

    #[must_use]
    pub fn write_json(entries: &[Self]) -> String {
        String::from_utf8(Json::to_bytes(entries).expect("a world list encodes"))
            .expect("JSON is UTF-8")
    }
}
