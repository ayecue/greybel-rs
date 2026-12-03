mod manifest;
mod project;

pub use manifest::{
    BaseManifest, BuildMode, BuildSettings, BuildSettingsOverlay, DeploySettings, DiagnosticCode,
    DiagnosticLevel, DiagnosticSettings, Feature, Format, Indentation, InstallerSettings,
    LineLimits, ListFormat, Manifest, ManifestOverlay, ManifestPathError, MultilineStringStyle,
    Profile, ProfileError, RunSettings, RunSettingsOverlay, RunUser, SourceSettings,
    SourceSettingsOverlay, SyntaxFeature, SyntaxSettings, VariableFile, VariableSettings,
};
#[cfg(feature = "runtime")]
pub use project::LaunchTarget;
pub use project::{OpenOptions, Project, ProjectError};
