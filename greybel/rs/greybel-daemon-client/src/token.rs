//! Opens a daemon connection with the token of the daemon's token file.

use std::future::Future;

use greybel_daemon_server::DaemonAccess;

use crate::ConnectFailure;

/// The token a client opens a daemon connection with. A daemon binds its port before it writes its token file, and
/// writes the file before it accepts connections, so a client denied with a token that has changed since it read it
/// opened the connection to the daemon that replaced the previous one, and opens it again with the new token.
pub(crate) struct TokenHandshake<'a> {
    access: &'a DaemonAccess,
}

impl<'a> TokenHandshake<'a> {
    pub(crate) const fn new(access: &'a DaemonAccess) -> Self {
        Self { access }
    }

    /// Connects with `connect`, then opens the connection with `open` and the token of the token file; after a
    /// denial, connects and opens once more when the token changed meanwhile. The token file is read after
    /// connecting, so a port without a daemon is reported as such, not as a missing token file.
    pub(crate) async fn open<S, T, C, CF, O, OF>(
        &self,
        connect: C,
        open: O,
    ) -> Result<T, ConnectFailure>
    where
        C: Fn() -> CF,
        CF: Future<Output = Result<S, ConnectFailure>>,
        O: Fn(S, String) -> OF,
        OF: Future<Output = Result<T, ConnectFailure>>,
    {
        let stream = connect().await?;
        let token = self.read()?;

        match open(stream, token.clone()).await {
            Err(ConnectFailure::Denial { port, token_file }) => {
                let current = self.read()?;

                if current == token {
                    Err(ConnectFailure::Denial { port, token_file })
                } else {
                    open(connect().await?, current).await
                }
            }
            result => result,
        }
    }

    fn read(&self) -> Result<String, ConnectFailure> {
        self.access
            .read_token()
            .map_err(|source| ConnectFailure::Token {
                token_file: self.access.token_file.clone(),
                source,
            })
    }
}

#[cfg(test)]
#[path = "tests/token.rs"]
mod tests;
