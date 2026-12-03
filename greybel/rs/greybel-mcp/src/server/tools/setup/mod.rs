mod game;
mod game_probe;

use game::GameTarget;
use game_probe::GameProbe;
use greyhack_setup::SetupError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::Server;
use crate::server::request::{OptionalText, into_tool_contents};

#[derive(Debug, thiserror::Error)]
enum SetupToolError {
    #[error("{0}")]
    Setup(#[from] SetupError),
    #[error("`{action}` needs `bepinex`: 5 (stable, recommended) or 6 (beta).")]
    MissingBepInEx { action: &'static str },
    #[error("BepInEx {0} doesn't exist; use 5 (stable, recommended) or 6 (beta).")]
    UnknownBepInEx(u8),
    #[error("`set_port` needs `port`, from 1 to 65535.")]
    MissingPort,
    #[error("The setup stopped: {0}")]
    Task(String),
}

into_tool_contents!(SetupToolError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetupStatusRequest {
    /// Grey Hack's folder; defaults to GREY_HACK_PATH, then the Steam libraries.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub game: Option<String>,
}

/// A change to Grey Hack's setup.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SetupAction {
    /// Downloads and installs BepInEx `bepinex`, replacing an installed one; plugins and settings stay.
    InstallBepinex,
    /// Removes BepInEx; plugins and settings stay.
    RemoveBepinex,
    /// Downloads and installs the message hook release this Greybel uses, for BepInEx `bepinex` or the installed one.
    InstallHook,
    /// Removes the message hook.
    RemoveHook,
    /// Sets the port the message hook listens on to `port`.
    SetPort,
    /// Removes the duplicate libsteam_api.dylib that crashes Grey Hack under BepInEx on macOS.
    RemoveDuplicateSteamApi,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GameSetupRequest {
    /// The change to make: `install_bepinex`, `remove_bepinex`, `install_hook`, `remove_hook`, `set_port` or
    /// `remove_duplicate_steam_api`.
    pub action: SetupAction,
    /// BepInEx version: 5 (stable, recommended) or 6 (beta). Needed by `install_bepinex`; `install_hook` defaults to
    /// the installed one.
    pub bepinex: Option<u8>,
    /// Port for `set_port`, from 1 to 65535; the hook's default is 7777.
    pub port: Option<u16>,
    /// Grey Hack's folder; defaults to GREY_HACK_PATH, then the Steam libraries.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub game: Option<String>,
}

impl Server {
    /// Whether this server may run programs in the game and a single-player game responds.
    pub(in crate::server) async fn is_game_available(&self) -> bool {
        self.options.allow_game
            && GameProbe {
                port: self.options.port,
            }
            .is_reachable()
            .await
    }
}

#[tool_router(router = setup_status_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Reports Grey Hack's setup for Greybel as JSON, changing nothing: the game folder, BepInEx, the message hook and its version, the port, `readinessText` (whether the hook connects, or what is missing), the Steam launch option macOS and Linux need, and the BepInEx and hook releases an installation would download. With `--allow-game`, `mcpGameText` names the port in-game runs use and whether the message hook responds there (the status above describes the Steam installation, whose port can differ from a test copy's), and with a running game `terminalAreaText` gives the terminal's text area for a new and a maximised window, for `window_width` and `window_height`. `mcpGameAccessText` appears when this server was started without `--allow-game` and runs programs only in the simulated world."
    )]
    async fn game_setup_status(
        &self,
        Parameters(params): Parameters<SetupStatusRequest>,
    ) -> Result<String, SetupToolError> {
        let has_game_access = self.options.allow_game;
        let probe = if has_game_access {
            Some(
                GameProbe {
                    port: self.options.port,
                }
                .probe()
                .await,
            )
        } else {
            None
        };

        tokio::task::spawn_blocking(move || {
            Ok(GameTarget::locate(params.game.as_deref())?.report(probe))
        })
        .await
        .map_err(|error| SetupToolError::Task(error.to_string()))?
    }
}

#[tool_router(router = game_setup_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Changes Grey Hack's setup for Greybel, one action at a time: `install_bepinex` (with `bepinex` 5 or 6), `remove_bepinex`, `install_hook` (the message hook release this Greybel uses), `remove_hook`, `set_port` (with `port`) or `remove_duplicate_steam_api`. Downloads are checked against pinned hashes. Returns the progress and the new status; read the status with game_setup_status first. Grey Hack must be restarted afterwards."
    )]
    async fn game_setup(
        &self,
        Parameters(params): Parameters<GameSetupRequest>,
    ) -> Result<String, SetupToolError> {
        tokio::task::spawn_blocking(move || {
            GameTarget::locate(params.game.as_deref())?.apply(&params)
        })
        .await
        .map_err(|error| SetupToolError::Task(error.to_string()))?
    }
}
