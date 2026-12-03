use std::path::PathBuf;

use super::MessageHook;
use crate::error::{SetupError, SetupResult};
use crate::game::GameLayout;

pub struct HookConfig<'a> {
    game: &'a GameLayout,
}

impl<'a> HookConfig<'a> {
    const GENERAL: &'static str = "[General]";

    #[must_use]
    pub fn new(game: &'a GameLayout) -> Self {
        Self { game }
    }

    #[must_use]
    pub fn path(&self) -> PathBuf {
        self.game
            .config_folder()
            .join(format!("{}.cfg", MessageHook::GUID))
    }

    #[must_use]
    pub fn port(&self) -> Option<u16> {
        let text = std::fs::read_to_string(self.path()).ok()?;

        text.lines().find_map(Self::parse_port_line)
    }

    pub fn set_port(&self, port: u16) -> SetupResult<()> {
        self.write(Self::replace_port(
            &std::fs::read_to_string(self.path()).unwrap_or_default(),
            port,
        ))
    }

    #[must_use]
    pub fn features(&self) -> Option<String> {
        let text = std::fs::read_to_string(self.path()).ok()?;

        text.lines()
            .find_map(|line| Self::parse_setting(line, "Features").map(str::to_owned))
    }

    pub fn set_features(&self, features: &str) -> SetupResult<()> {
        let features = features
            .split(',')
            .map(str::trim)
            .filter(|feature| !feature.is_empty())
            .collect::<Vec<_>>()
            .join(",");
        let text = std::fs::read_to_string(self.path()).unwrap_or_default();

        self.write(Self::replace_setting(&text, "Features", &features))
    }

    #[must_use]
    pub fn replace_port(config: &str, port: u16) -> String {
        Self::replace(config, &format!("Port = {port}"), |line| {
            Self::parse_port_line(line).is_some()
        })
    }

    #[must_use]
    pub fn replace_features(config: &str, features: &str) -> String {
        Self::replace_setting(config, "Features", features)
    }

    fn replace_setting(config: &str, key: &str, value: &str) -> String {
        Self::replace(config, &format!("{key} = {value}"), |line| {
            Self::parse_setting(line, key).is_some()
        })
    }

    fn write(&self, text: String) -> SetupResult<()> {
        let path = self.path();
        let folder = self.game.config_folder();

        std::fs::create_dir_all(&folder).map_err(SetupError::map_io(&folder))?;

        std::fs::write(&path, text).map_err(SetupError::map_io(&path))
    }

    fn replace(config: &str, line: &str, matches: impl Fn(&str) -> bool) -> String {
        let lines: Vec<&str> = config.split_inclusive('\n').collect();

        if let Some(index) = lines
            .iter()
            .position(|line| matches(line.trim_end_matches(['\r', '\n'])))
        {
            let line_break = &lines[index][lines[index].trim_end_matches(['\r', '\n']).len()..];
            let mut lines: Vec<String> = lines.iter().map(|&line| line.to_owned()).collect();

            lines[index] = format!("{line}{line_break}");

            return lines.concat();
        }

        if let Some(index) = lines.iter().position(|line| {
            line.trim_end_matches(['\r', '\n']) == Self::GENERAL && line.ends_with('\n')
        }) {
            let mut lines: Vec<String> = lines.iter().map(|&line| line.to_owned()).collect();

            lines[index] = format!("{}\n\n{line}\n", Self::GENERAL);

            return lines.concat();
        }

        if config.is_empty() {
            format!("{}\n\n{line}\n", Self::GENERAL)
        } else {
            format!("{}\n\n{}\n\n{line}\n", config.trim_end(), Self::GENERAL)
        }
    }

    fn parse_port_line(line: &str) -> Option<u16> {
        let value = Self::parse_setting(line, "Port")?;

        (!value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| value.parse().ok())
            .flatten()
    }

    fn parse_setting<'text>(line: &'text str, key: &str) -> Option<&'text str> {
        let value = line.strip_prefix(key)?.trim_start_matches([' ', '\t']);
        let value = value.strip_prefix('=')?.trim_matches([' ', '\t', '\r']);

        Some(value)
    }
}
