use std::ffi::OsString;

/// Environment variables the renderer needs for paths, locales, fonts and Windows system folders.
pub struct RendererEnvironment;

impl RendererEnvironment {
    const NAMES: [&str; 22] = [
        "APPDATA",
        "COMSPEC",
        "FONTCONFIG_FILE",
        "FONTCONFIG_PATH",
        "HOME",
        "LANG",
        "LC_ALL",
        "LC_CTYPE",
        "LOCALAPPDATA",
        "OS",
        "PATH",
        "PATHEXT",
        "PROGRAMDATA",
        "SYSTEMDRIVE",
        "SYSTEMROOT",
        "TEMP",
        "TMP",
        "TMPDIR",
        "USERPROFILE",
        "WINDIR",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
    ];

    pub fn variables() -> Vec<(OsString, OsString)> {
        std::env::vars_os()
            .filter(|(name, _)| {
                Self::NAMES.contains(&name.to_string_lossy().to_uppercase().as_str())
            })
            .collect()
    }
}
