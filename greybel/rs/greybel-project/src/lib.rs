//! Reads a GreyScript project's `greybel.json`: defaulted settings ([`Manifest`]), whose types and JSON codec are
//! generated from `schemas/greybel`, and manifest discovery ([`Project::open`]). The `builder` and `runtime` features
//! construct its builds and runs. All front-ends use this crate, giving the CLI, MCP server, language server, and
//! greybel-vs consistent behavior.

mod manifest;
mod project;

pub use manifest::{
    BaseManifest, BuildMode, BuildSettings, BuildSettingsOverlay, DeploySettings, DiagnosticCode,
    DiagnosticLevel, DiagnosticSettings, Format, Indentation, InstallerSettings, LineLimits,
    ListFormat, Manifest, ManifestOverlay, MultilineStringStyle, Profile, ProfileError,
    RunSettings, RunSettingsOverlay, RunUser, SourceSettings, SourceSettingsOverlay, SyntaxFeature,
    SyntaxSettings, VariableFile, VariableSettings,
};
#[cfg(feature = "runtime")]
pub use project::Place;
pub use project::{OpenOptions, Project, ProjectError};
