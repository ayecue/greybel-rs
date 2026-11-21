//! MCP stdio server for GreyScript and MiniScript API references, language-server diagnostics, builds and
//! transformations, and program execution in simulated worlds or Grey Hack.

mod server;
pub mod skills;

use rmcp::ServiceExt as _;
pub use server::{ReleaseCheck, ReleaseStatus, RuntimeEnvironment, Server, ServerOptions};

#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error("{0}")]
    Start(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("{0}")]
    Wait(#[source] Box<dyn std::error::Error + Send + Sync>),
}

impl Server {
    /// Serves the tools on stdin/stdout until the client disconnects. Requires a Tokio `LocalSet`.
    ///
    /// # Errors
    ///
    /// Returns why the service didn't start or ended with a failure.
    pub async fn serve_stdio(self) -> Result<(), ServeError> {
        let service = self
            .serve(rmcp::transport::stdio())
            .await
            .map_err(|error| ServeError::Start(Box::new(error)))?;

        service
            .waiting()
            .await
            .map(|_| ())
            .map_err(|error| ServeError::Wait(Box::new(error)))
    }
}
