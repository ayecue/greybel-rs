mod definition;
mod protocol;
mod size;
mod version;

pub use definition::{CoreUse, Definition};
pub use protocol::{
    Flavour, Handshake, HealthCheckSetting, Message, Peer, Protocol, Response, ResponseBody, Role,
    Security, SecurityLevel, Stream, StreamField,
};
pub use version::Status;

/// Generates a public `span()` method for each declaration's source position.
macro_rules! declared_at {
    ($($declaration:ty),* $(,)?) => {
        $(
            impl $declaration {
                /// Returns declaration source position.
                #[must_use]
                pub fn span(&self) -> typedef_schema::Span {
                    self.span
                }
            }
        )*
    };
}

declared_at!(Message, Peer, Protocol, StreamField);
