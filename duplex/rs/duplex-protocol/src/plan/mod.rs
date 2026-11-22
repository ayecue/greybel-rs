mod migration;
mod protocol;

pub use migration::{MessageMigration, MigrationPlan, MigrationPlanError};
pub use protocol::{
    MessagePlan, ProtocolPlan, ResponseBodyPlan, ResponsePlan, RolePlan, StreamPlan, VersionPlan,
};
use typecast_binary_layout::BinaryLayout;
use typedef_schema::MinorVersionTable;

use crate::model::Definition;

/// Generation plan for a major's latest minor.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan<'d> {
    pub definition: &'d Definition,
    /// The binary layout of the declared types, with the patterns of the messages' types in its requirements.
    pub layout: BinaryLayout<'d>,
    pub protocol: Option<ProtocolPlan<'d>>,
}

impl<'d> Plan<'d> {
    /// Resolves the generation plan for the latest minor in `major`.
    #[must_use]
    pub fn of(major: MinorVersionTable<'d, Definition>) -> Self {
        let latest = major.latest();
        let definition = &latest.definition;
        let mut layout = BinaryLayout::of(&definition.schema, latest.additions.types());

        if let Some(protocol) = definition.protocol() {
            for message in protocol.messages() {
                for ty in message.types() {
                    layout.add_patterns_of(ty);
                }
            }
        }

        Self {
            definition,
            protocol: definition
                .protocol()
                .map(|protocol| ProtocolPlan::of(major, &layout, protocol)),
            layout,
        }
    }
}
