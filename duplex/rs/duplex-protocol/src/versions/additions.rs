use typedef_schema::AdditionTable;

use crate::model::{Message, Role};

/// The minor that introduced each field, variant, member and message of a protocol definition, with 0 for those of the
/// major's first version.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProtocolAdditionTable {
    types: AdditionTable,
    messages: [Vec<u16>; 2],
}

impl ProtocolAdditionTable {
    #[must_use]
    pub fn types(&self) -> &AdditionTable {
        &self.types
    }

    #[must_use]
    pub fn resolve_message_minor(&self, message: &Message) -> u16 {
        self.messages[usize::from(message.receiver.id())]
            .get(message.id as usize)
            .copied()
            .unwrap_or(0)
    }

    pub(crate) fn set_types(&mut self, types: AdditionTable) {
        self.types = types;
    }

    pub(crate) fn set_message(&mut self, receiver: Role, id: u32, minor: u16) {
        let minors = &mut self.messages[usize::from(receiver.id())];
        let index = id as usize;

        if minors.len() <= index {
            minors.resize(index + 1, 0);
        }

        minors[index] = minor;
    }
}
