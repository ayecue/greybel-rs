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

/// The game a request names, on this platform.
pub struct GameTarget {
    platform: Platform,
    layout: GameLayout,
}

impl GameTarget {
    const NO_GAME_ACCESS: &str = "This MCP server runs programs only in the simulated world: `run` with `in_game` and `import` need a server started with `greybel mcp --allow-game`.";

    pub fn of(game: Option<&str>) -> Result<Self, SetupError> {
        let platform = Platform::current()?;
        let layout = GameLocator::new(platform).require(game.map(Path::new))?;

        Ok(Self { platform, layout })
    }

    /// The status as JSON; without game access, `mcpGameAccessText` says that this server runs no programs in the
    /// game.
    pub fn report(&self, has_game_access: bool) -> String {
        let report = GameStatus::read(&self.layout, self.platform).create_report(self.platform);
        let text = Json::to_bytes(&report).unwrap_or_default();
        let mut value: serde_json::Value = serde_json::from_slice(&text).unwrap_or_default();

        if !has_game_access && let Some(fields) = value.as_object_mut() {
            fields.insert("mcpGameAccessText".to_owned(), Self::NO_GAME_ACCESS.into());
        }

        serde_json::to_string_pretty(&value).unwrap_or_default()
    }

    /// Applies `request`'s change to the game and returns its progress lines and the status afterwards.
    pub fn apply(&self, request: &GameSetupRequest) -> Result<String, SetupToolError> {
        let downloader = Downloader::new(Downloader::default_cache_folder(self.platform));
        let setup = Setup::new(self.layout.clone(), self.platform, &downloader);
        let major = Self::bepinex_major(request.bepinex)?;
        let mut lines = Vec::new();
        let mut progress = |line: String| lines.push(line);

        match request.action {
            SetupAction::InstallBepinex => {
                let major = major.ok_or(SetupToolError::MissingBepInEx {
                    action: "install_bepinex",
                })?;

                setup.install_bepinex(&BepInExSource::Download(major), &mut progress)?;
            }
            SetupAction::RemoveBepinex => setup.remove_bepinex(&mut progress)?,
            SetupAction::InstallHook => {
                let release = HookRelease::find(
                    &downloader,
                    MessageHook::DEFAULT_REPOSITORY,
                    Some(&MessageHook::release_tag()),
                )?;

                setup.install_hook(major, &HookSource::Release(release), &mut progress)?;
            }
            SetupAction::RemoveHook => setup.remove_hook(&mut progress)?,
            SetupAction::SetPort => {
                let port = request
                    .port
                    .filter(|&port| port != 0)
                    .ok_or(SetupToolError::MissingPort)?;

                setup.configure_port(u32::from(port), &mut progress)?;
            }
            SetupAction::RemoveDuplicateSteamApi => {
                setup.remove_duplicate_steam_api(&mut progress)?
            }
        }

        lines.push(self.report(true));

        Ok(lines.join("\n"))
    }

    fn bepinex_major(number: Option<u8>) -> Result<Option<BepInExMajor>, SetupToolError> {
        number
            .map(|number| {
                BepInExMajor::from_number(number).ok_or(SetupToolError::UnknownBepInEx(number))
            })
            .transpose()
    }
}
