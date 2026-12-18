mod game;
mod game_probe;

use std::path::PathBuf;

use game::GameTarget;
use game_probe::GameProbe;
use greybel_doctor::{Doctor, DoctorError, DoctorReport, Fix, HookPort, TaskPolicy};
use greyhack_setup::SetupError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::Server;
use crate::server::request::{Feature, OptionalText, into_tool_contents};

#[derive(Debug, thiserror::Error)]
enum SetupToolError {
    #[error("{0}")]
    Setup(#[from] SetupError),
    #[error("{0}")]
    Doctor(#[from] DoctorError),
    #[error("`{action}` needs `bepinex`: 5 (stable, recommended) or 6 (beta).")]
    MissingBepInEx { action: &'static str },
    #[error("BepInEx {0} doesn't exist; use 5 (stable, recommended) or 6 (beta).")]
    UnknownBepInEx(u8),
    #[error("`set_port` needs `port`, from 1 to 65535.")]
    MissingPort,
    #[error(
        "`set_features` needs `features`: a list such as `[\"terminal-extension\"]`, or `[]` for none."
    )]
    MissingFeatures,
    #[error("No check of `doctor` has the fix `{fix}`; the report's fixes are: {available}.")]
    AbsentFix { fix: String, available: String },
    #[error("The setup stopped: {0}")]
    Task(String),
}

into_tool_contents!(SetupToolError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DoctorRequest {
    /// Grey Hack's folder; defaults to GREY_HACK_PATH, then the Steam libraries.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub game: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DoctorFixRequest {
    /// The id of a fix of the `doctor` report: `update-greybel`, `install-toolchain`,
    /// `update-daemon`, `install-bepinex`, `install-hook`, `remove-duplicate-steam-api` or `set-features`.
    pub fix: String,
    /// Lets `update-daemon` stop the daemon's running tasks, such as runs and builds; get the user's approval first.
    #[serde(default)]
    pub can_stop_tasks: bool,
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
    /// Sets the Greybel features the message hook enables to `features`.
    SetFeatures,
    /// Removes the duplicate libsteam_api.dylib that crashes Grey Hack under BepInEx on macOS.
    RemoveDuplicateSteamApi,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GameRequest {
    /// The change to make: `install_bepinex`, `remove_bepinex`, `install_hook`, `remove_hook`, `set_port`,
    /// `set_features` or `remove_duplicate_steam_api`.
    pub action: SetupAction,
    /// BepInEx version: 5 (stable, recommended) or 6 (beta). Needed by `install_bepinex`; `install_hook` defaults to
    /// the installed one.
    pub bepinex: Option<u8>,
    /// Port for `set_port`, from 1 to 65535; the hook's default is 7777.
    pub port: Option<u16>,
    /// Features for `set_features`, such as `["terminal-extension"]`, the default; `[]` disables every feature.
    pub features: Option<Vec<Feature>>,
    /// Grey Hack's folder; defaults to GREY_HACK_PATH, then the Steam libraries.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub game: Option<String>,
}

impl Server {
    const NO_GAME_ACCESS: &str = "This MCP server runs programs only in the simulated world: `run` with `in_game`, `import_into_game`, `doctor_fix` and `game` need a server started with `greybel mcp --allow-game`.";

    pub(in crate::server) async fn is_game_available(&self) -> bool {
        self.options.allow_game
            && GameProbe {
                port: self.options.port,
            }
            .is_reachable()
            .await
    }

    fn create_doctor(&self, game: Option<String>) -> Doctor {
        let mut options = self.options.doctor.clone();

        if let Some(game) = game {
            options.game = Some(PathBuf::from(game));
        }

        if self.options.allow_game {
            options.hook_port = Some(HookPort {
                port: self.options.port,
                origin: "this MCP server's `--port`".to_owned(),
            });
        }

        Doctor::new(options)
    }

    async fn describe_report(&self, report: &DoctorReport) -> String {
        let mut value: serde_json::Value =
            serde_json::from_str(&report.to_json()).unwrap_or_default();

        if let Some(fields) = value.as_object_mut() {
            if self.options.allow_game {
                let port = self.options.port;

                fields.insert(
                    "mcpGameText".to_owned(),
                    format!(
                        "In-game runs of this server use the message hook on port {port}, the port it was started \
                         with (`--port`); the `hook-connection` check describes it."
                    )
                    .into(),
                );

                if let Some(text) = (GameProbe { port }).describe_terminal_area().await {
                    fields.insert("terminalAreaText".to_owned(), text.into());
                }
            } else {
                fields.insert("mcpGameAccessText".to_owned(), Self::NO_GAME_ACCESS.into());
            }
        }

        serde_json::to_string_pretty(&value).unwrap_or_default()
    }
}

#[tool_router(router = doctor_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Checks Greybel and Grey Hack's setup for it, changing nothing, and returns the report as JSON: `checks` lists each check with its `id`, `area` (`programs`, `toolchains`, `daemon`, `game`, `hook`), `state` (`ok`, `warning`, `problem`, `unknown`), `title` and `detail`, the `fix` doctor_fix applies (its key is the fix's id, such as `install-hook`) and the `manual` step the user takes when there is no fix, such as a command to copy or a Steam launch option. It covers blocked programs, a newer release, this version's programs in the toolchain store, the daemon, BepInEx, the message hook and its version, features and connection. With `--allow-game`, the hook check connects to the port of this server's in-game runs and warns when the game that responds isn't the inspected folder's, `mcpGameText` names the port, and with a running game `terminalAreaText` gives the terminal's text area for a new and a maximised window, for `window_width` and `window_height`. `mcpGameAccessText` appears when this server was started without `--allow-game`."
    )]
    async fn doctor(
        &self,
        Parameters(params): Parameters<DoctorRequest>,
    ) -> Result<String, SetupToolError> {
        let doctor = self.create_doctor(params.game);
        let report = tokio::task::spawn_blocking(move || doctor.check())
            .await
            .map_err(|error| SetupToolError::Task(error.to_string()))?;

        Ok(self.describe_report(&report).await)
    }
}

#[tool_router(router = game_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Applies one fix of the `doctor` report by its id, such as `install-hook`, and returns its progress and the new report. Fixes download releases checked against pinned hashes (`update-greybel`, `install-toolchain`, `install-bepinex`, `install-hook`), replace the daemon (`update-daemon`; with running tasks only with `can_stop_tasks`), or change the game's folder (`remove-duplicate-steam-api`, `set-features`); changes to the game need it closed and take effect when it starts again. After `update-greybel`, the MCP server must be restarted. Get the user's approval first."
    )]
    async fn doctor_fix(
        &self,
        Parameters(params): Parameters<DoctorFixRequest>,
    ) -> Result<String, SetupToolError> {
        let doctor = self.create_doctor(params.game);
        let tasks = if params.can_stop_tasks {
            TaskPolicy::Stop
        } else {
            TaskPolicy::Retain
        };
        let id = params.fix;
        let (mut lines, report) = tokio::task::spawn_blocking(move || {
            let report = doctor.check();
            let fix = report.find_fix(&id).cloned().ok_or_else(|| {
                let ids: Vec<&str> = report.fixes().iter().map(|fix| fix.id()).collect();

                SetupToolError::AbsentFix {
                    fix: id.clone(),
                    available: if ids.is_empty() {
                        "none".to_owned()
                    } else {
                        ids.join(", ")
                    },
                }
            })?;
            let mut lines = Vec::new();

            doctor.apply(&fix, tasks, &mut |line| lines.push(line))?;

            if let Fix::UpdateGreybel { version } = &fix {
                lines.push(format!(
                    "greybel {version} is installed. Restart the MCP server to use it, then run `doctor` again."
                ));
            }

            Ok::<_, SetupToolError>((lines, doctor.check()))
        })
        .await
        .map_err(|error| SetupToolError::Task(error.to_string()))??;

        lines.push(self.describe_report(&report).await);

        Ok(lines.join("\n"))
    }

    #[tool(
        description = "Changes Grey Hack's setup for Greybel, one action at a time, for choices `doctor_fix` doesn't make: `install_bepinex` (with `bepinex` 5 or 6), `remove_bepinex`, `install_hook` (the message hook release this Greybel uses), `remove_hook`, `set_port` (with `port`), `set_features` (with `features`) or `remove_duplicate_steam_api`. Downloads are checked against pinned hashes. Returns the progress and the new status. Grey Hack must be closed, and restarted afterwards."
    )]
    async fn game(
        &self,
        Parameters(params): Parameters<GameRequest>,
    ) -> Result<String, SetupToolError> {
        tokio::task::spawn_blocking(move || {
            GameTarget::locate(params.game.as_deref())?.apply(&params)
        })
        .await
        .map_err(|error| SetupToolError::Task(error.to_string()))?
    }
}
