//! Parsing, validation, versioning, and planning for duplex definitions: protocols built on the schema language of
//! typedef-schema, whose types they declare.

mod constraints;
mod fingerprint;
mod model;
mod names;
mod plan;
mod syntax;
mod versions;

pub use model::{
    CoreUse, Definition, Flavour, Handshake, HealthCheckSetting, Message, Peer, Protocol, Response,
    ResponseBody, Role, Security, SecurityLevel, Status, Stream, StreamField,
};
pub use names::{MessageSegment, Symbol};
pub use plan::{
    MessageMigration, MessagePlan, MigrationPlan, MigrationPlanError, Plan, ProtocolPlan,
    ResponseBodyPlan, ResponsePlan, RolePlan, StreamPlan, VersionPlan,
};
pub use versions::ProtocolAdditionTable;
