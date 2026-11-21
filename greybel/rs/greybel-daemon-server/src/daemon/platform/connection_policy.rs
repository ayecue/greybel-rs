use crate::protocol::server::DaemonInfo;

/// Which clients may use the daemon, and what they learn about it when they connect.
pub trait ConnectionPolicy {
    /// Whether a client that opens with `token` may use the daemon.
    fn admits(&self, token: &str) -> bool;

    /// The description a client gets when it connects.
    fn info(&self) -> DaemonInfo;
}
