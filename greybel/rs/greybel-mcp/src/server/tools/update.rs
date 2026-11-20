//! Implements `update_check` when the host program provides a [`ReleaseCheck`].

use rmcp::{tool, tool_router};

use crate::server::Server;
use crate::server::request::into_tool_contents;

/// Looks up the newest release of the program serving MCP; `greybel mcp` provides it.
pub trait ReleaseCheck: std::fmt::Debug + Send + Sync {
    /// The running version and the newest released one, or why the newest is unknown.
    fn check(&self) -> Result<ReleaseStatus, String>;
}

/// The running version of the program and the newest released one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseStatus {
    pub current: String,
    pub newest: String,
    /// Whether `newest` is newer than `current`.
    pub has_update: bool,
}

#[derive(Debug, thiserror::Error)]
enum UpdateCheckError {
    #[error("The newest release couldn't be read: {0}")]
    Release(String),
}

into_tool_contents!(UpdateCheckError);

#[tool_router(router = update_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Reports whether a newer greybel release is available. Updating requires the user to run `greybel update` and restart the MCP server."
    )]
    async fn update_check(&self) -> Result<String, UpdateCheckError> {
        let Some(check) = self.options.release_check.clone() else {
            return Err(UpdateCheckError::Release(
                "this server has no release source".to_owned(),
            ));
        };
        let status = tokio::task::spawn_blocking(move || check.check())
            .await
            .map_err(|error| UpdateCheckError::Release(error.to_string()))?
            .map_err(UpdateCheckError::Release)?;

        Ok(if status.has_update {
            format!(
                "greybel {} is available; this is {}. Run `greybel update`, then restart the MCP server.",
                status.newest, status.current
            )
        } else {
            format!("greybel {} is the newest version.", status.current)
        })
    }
}
