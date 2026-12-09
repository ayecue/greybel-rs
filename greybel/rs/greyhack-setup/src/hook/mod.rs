mod config;
mod installer;
mod release;

use std::net::{Ipv4Addr, TcpListener};

pub use self::config::HookConfig;
pub use self::installer::HookInstaller;
pub use self::release::{HookRelease, ReleaseAsset};
use crate::bepinex::BepInExMajor;

pub struct MessageHook;

impl MessageHook {
    pub const DEFAULT_FEATURES: &'static str = "terminal-extension";
    pub const DEFAULT_PORT: u16 = greyhack_message_hook_client::protocol::DEFAULT_PORT;
    pub const DEFAULT_REPOSITORY: &'static str = greybel_endpoints::GITHUB_REPOSITORY;
    pub const GUID: &'static str = "GreyHackMessageHook";
    pub const TERMINAL_EXTENSION: &'static str = "terminal-extension";
    pub const VERSION: &'static str = env!("MESSAGE_HOOK_VERSION");

    #[must_use]
    pub fn resolve_assembly_name(major: BepInExMajor) -> &'static str {
        match major {
            BepInExMajor::Stable => "GreyHackMessageHook5",
            BepInExMajor::Beta => "GreyHackMessageHook",
        }
    }

    #[must_use]
    pub fn release_tag() -> String {
        format!("greyhack-message-hook/v{}", Self::VERSION)
    }

    #[must_use]
    pub fn is_port_in_use(port: u16) -> bool {
        TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_err()
    }
}
