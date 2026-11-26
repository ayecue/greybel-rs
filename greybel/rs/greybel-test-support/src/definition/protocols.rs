//! Loads checked-in protocol definitions and generated TypeScript/C# outputs for tests.

use std::path::Path;

use duplex_test_support::generated::{self, Definition, GeneratedFolder};
use typedef_schema::MinorVersionTable;

/// Protocol-module import specifier in generated TypeScript role modules.
pub const PROTOCOL: &str = "./protocol.generated.js";

/// Loads definition `name`'s minor-version table for `major` from `PROTOCOLS`.
#[must_use]
pub fn major(name: &str, major: u16) -> MinorVersionTable<'static, Definition> {
    generated::load_major(Path::new(env!("PROTOCOLS")).join(name), major)
}

/// Creates a generated-folder checker for `greybel/ts/<package>`, owned by crate `package`.
#[must_use]
pub fn typescript(package: &'static str) -> GeneratedFolder {
    GeneratedFolder::create_typescript(Path::new(env!("GREYBEL_TS")).join(package), package)
}

/// Creates a generated-folder checker for `apps/ts/<app>`, owned by crate `package`.
#[must_use]
pub fn app_typescript(app: &str, package: &'static str) -> GeneratedFolder {
    GeneratedFolder::create_typescript(Path::new(env!("APPS_TS")).join(app), package)
}

/// Creates a generated-folder checker for `greybel/dotnet/<folder>`, owned by crate `package`.
#[must_use]
pub fn csharp(folder: &str, package: &'static str) -> GeneratedFolder {
    GeneratedFolder::create_csharp(Path::new(env!("GREYBEL_DOTNET")).join(folder), package)
}
