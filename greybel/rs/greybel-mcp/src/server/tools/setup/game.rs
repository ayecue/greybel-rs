use std::fmt::Write as _;
use std::path::Path;

use greyhack_setup::bepinex::BepInExMajor;
use greyhack_setup::game::{GameLayout, GameLocator};
use greyhack_setup::hook::{HookRelease, MessageHook};
use greyhack_setup::{
    BepInExSource, Downloader, GameStatus, HookSource, Platform, Setup, SetupError,
};
use typecast_core::Codec;
use typecast_json::Json;

use super::game_probe::GameProbeReport;
use super::{GameSetupRequest, SetupAction, SetupToolError};

pub struct GameTarget {
    platform: Platform,
    layout: GameLayout,
}

impl GameTarget {
    const NO_GAME_ACCESS: &str = "This MCP server runs programs only in the simulated world: `run` with `in_game` and `import` need a server started with `greybel mcp --allow-game`.";

    pub fn locate(game: Option<&str>) -> Result<Self, SetupError> {
        let platform = Platform::detect()?;
        let layout = GameLocator::new(platform).require(game.map(Path::new))?;

        Ok(Self { platform, layout })
    }

    pub fn report(&self, probe: Option<GameProbeReport>) -> String {
        let mut value = self.read_status();

        if let Some(fields) = value.as_object_mut() {
            match probe {
                None => {
                    fields.insert("mcpGameAccessText".to_owned(), Self::NO_GAME_ACCESS.into());
                }
                Some(probe) => {
                    let installed_port = fields
                        .get("status")
                        .and_then(|status| status.get("port"))
                        .and_then(serde_json::Value::as_u64);
                    let mut text = probe.connection_text;

                    if let Some(installed_port) =
                        installed_port.filter(|port| *port != u64::from(probe.port))
                    {
                        let _ = write!(
                            text,
                            " The installation above listens on port {installed_port}; in-game runs of this server use \
                             the game on port {} instead, such as a test copy started with its own port.",
                            probe.port
                        );
                    }

                    fields.insert("mcpGameText".to_owned(), text.into());

                    if let Some(text) = probe.terminal_area_text {
                        fields.insert("terminalAreaText".to_owned(), text.into());
                    }
                }
            }
        }

        serde_json::to_string_pretty(&value).unwrap_or_default()
    }

    fn read_status(&self) -> serde_json::Value {
        let report = GameStatus::read(&self.layout, self.platform).create_report(self.platform);
        let text = Json::to_bytes(&report).unwrap_or_default();

        serde_json::from_slice(&text).unwrap_or_default()
    }

    pub fn apply(&self, request: &GameSetupRequest) -> Result<String, SetupToolError> {
        let downloader = Downloader::new(Downloader::resolve_default_cache_folder(self.platform));
        let setup = Setup::new(self.layout.clone(), self.platform, &downloader);
        let major = Self::parse_bepinex_major(request.bepinex)?;
        let mut lines = Vec::new();
        let mut record_progress = |line: String| lines.push(line);

        match request.action {
            SetupAction::InstallBepinex => {
                let major = major.ok_or(SetupToolError::MissingBepInEx {
                    action: "install_bepinex",
                })?;

                setup.install_bepinex(&BepInExSource::Download(major), &mut record_progress)?;
            }
            SetupAction::RemoveBepinex => setup.remove_bepinex(&mut record_progress)?,
            SetupAction::InstallHook => {
                let release = HookRelease::find(
                    &downloader,
                    MessageHook::DEFAULT_REPOSITORY,
                    Some(&MessageHook::release_tag()),
                )?;

                setup.install_hook(major, &HookSource::Release(release), &mut record_progress)?;
            }
            SetupAction::RemoveHook => setup.remove_hook(&mut record_progress)?,
            SetupAction::SetPort => {
                let port = request
                    .port
                    .filter(|&port| port != 0)
                    .ok_or(SetupToolError::MissingPort)?;

                setup.configure_port(u32::from(port), &mut record_progress)?;
            }
            SetupAction::RemoveDuplicateSteamApi => {
                setup.remove_duplicate_steam_api(&mut record_progress)?
            }
        }

        lines.push(serde_json::to_string_pretty(&self.read_status()).unwrap_or_default());

        Ok(lines.join("\n"))
    }

    fn parse_bepinex_major(number: Option<u8>) -> Result<Option<BepInExMajor>, SetupToolError> {
        number
            .map(|number| {
                BepInExMajor::from_number(number).ok_or(SetupToolError::UnknownBepInEx(number))
            })
            .transpose()
    }
}
