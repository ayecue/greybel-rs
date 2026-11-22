/// Definition version support status.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Status {
    /// Fully supported version.
    #[default]
    Current,
    /// Supported deprecated version. Peers receive the deprecation note on connection.
    Deprecation(String),
    /// Unsupported version. Peers cannot connect with it.
    Unavailable,
}
