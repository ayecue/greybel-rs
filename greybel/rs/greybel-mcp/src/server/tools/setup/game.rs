use std::path::Path;

use greyhack_setup::bepinex::BepInExMajor;
use greyhack_setup::game::{GameLayout, GameLocator};
use greyhack_setup::hook::{HookRelease, MessageHook};
use greyhack_setup::{
    BepInExSource, Downloader, GameStatus, HookSource, Platform, Setup, SetupError,
};
use typecast_core::Codec;
use typecast_json::Json;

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

    pub fn report(&self, has_game_access: bool, terminal_area: Option<String>) -> String {
        let report = GameStatus::read(&self.layout, self.platform).create_report(self.platform);
        let text = Json::to_bytes(&report).unwrap_or_default();
        let mut value: serde_json::Value = serde_json::from_slice(&text).unwrap_or_default();

        if let Some(fields) = value.as_object_mut() {
            if !has_game_access {
                fields.insert("mcpGameAccessText".to_owned(), Self::NO_GAME_ACCESS.into());
            }

            if let Some(text) = terminal_area {
                fields.insert("terminalAreaText".to_owned(), text.into());
            }
        }

        serde_json::to_string_pretty(&value).unwrap_or_default()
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

        lines.push(self.report(true, None));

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
