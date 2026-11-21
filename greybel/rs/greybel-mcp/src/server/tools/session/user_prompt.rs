use greybel_io::{Echo, Key};
use rmcp::service::ElicitationError;
use rmcp::{Peer, RoleServer};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::program::{InputKind, InputReply, InputRequest};
use crate::server::request::KeyInput;

/// Prompts the user of the MCP client for a program's input through elicitation, when the client supports it.
pub struct UserPrompt {
    peer: Peer<RoleServer>,
}

/// What the user types for a program.
#[derive(Debug, Deserialize, JsonSchema)]
struct TerminalInput {
    /// The text to type, or for a key press a character or key name such as `Enter` or `UpArrow`.
    input: String,
}

rmcp::elicit_safe!(TerminalInput);

/// Why the user's input is unavailable.
#[derive(Debug, thiserror::Error)]
pub enum UserPromptFailure {
    #[error(
        "The user wasn't prompted: the MCP client doesn't support elicitation, so input goes through session_input."
    )]
    NoElicitation,
    #[error("The user declined to enter the program's input.")]
    Refusal,
    #[error("The user's input couldn't be used: {0}")]
    Error(String),
}

impl UserPromptFailure {
    /// Whether elicitation is unavailable for subsequent input requests.
    pub const fn is_unsupported(&self) -> bool {
        matches!(self, Self::NoElicitation)
    }
}

impl UserPrompt {
    pub const fn new(peer: Peer<RoleServer>) -> Self {
        Self { peer }
    }

    pub async fn request(&self, request: &InputRequest) -> Result<InputReply, UserPromptFailure> {
        let prompt = request.prompt.trim();
        let message = match request.kind {
            InputKind::Line(Echo::Visible) => {
                format!("The Grey Hack program requests input: {prompt}")
            }
            InputKind::Line(Echo::Masked | Echo::Hidden) => {
                format!("The Grey Hack program requests hidden input, such as a password: {prompt}")
            }
            InputKind::Key => format!(
                "The Grey Hack program waits for a key press: {prompt} (a character, or a key name such as Enter)"
            ),
        };
        let text = match self.peer.elicit::<TerminalInput>(message).await {
            Ok(Some(input)) => input.input,
            Ok(None) | Err(ElicitationError::NoContent) => String::new(),
            Err(ElicitationError::CapabilityNotSupported) => {
                return Err(UserPromptFailure::NoElicitation);
            }
            Err(ElicitationError::UserDeclined | ElicitationError::UserCancelled) => {
                return Err(UserPromptFailure::Refusal);
            }
            Err(error) => return Err(UserPromptFailure::Error(error.to_string())),
        };

        Ok(match request.kind {
            InputKind::Line(_) => InputReply::Line(text),
            InputKind::Key => InputReply::Key(Self::key(&text)),
        })
    }

    /// Parses `text` as a key name, its first character, or Enter when empty.
    fn key(text: &str) -> Key {
        let text = text.trim();

        KeyInput::key_of(text)
            .or_else(|| text.chars().next().map(Key::Char))
            .unwrap_or(Key::Enter)
    }
}
