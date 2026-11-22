mod additions;
mod comparison;

use std::fmt::Write;

pub use additions::ProtocolAdditionTable;
use comparison::ProtocolComparison;
use typedef_schema::{DefinitionError, NameFingerprint, SchemaLibrary, VersionedDefinition};

use crate::fingerprint::Fingerprint;
use crate::model::Definition;

impl VersionedDefinition for Definition {
    type AdditionTable = ProtocolAdditionTable;

    const EXTENSION: &'static str = "protocol";

    fn parse(source: &str, library: &mut SchemaLibrary) -> Result<Self, DefinitionError> {
        Self::parse_in(source, library)
    }

    fn compare(
        older: &Self,
        old_additions: &ProtocolAdditionTable,
        newer: &Self,
        minor: u16,
    ) -> Result<ProtocolAdditionTable, DefinitionError> {
        ProtocolComparison::resolve_additions(older, old_additions, newer, minor)
    }

    fn compute_fingerprint(&self, additions: &ProtocolAdditionTable) -> u32 {
        Fingerprint::of(self, additions)
    }

    fn name_fingerprint(&self) -> u32 {
        let mut fingerprint = NameFingerprint::default();
        let _ = fingerprint.write_schema(&self.schema);

        if let Some(protocol) = &self.protocol {
            for message in &protocol.messages {
                let _ = write!(fingerprint, "{}", message.name);
                let _ = fingerprint.write_fields(&message.fields);
            }
        }

        fingerprint.into_hash()
    }
}
