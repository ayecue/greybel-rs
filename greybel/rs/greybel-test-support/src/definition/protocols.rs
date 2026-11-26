use std::path::Path;

use duplex_test_support::generated::{self, Definition, GeneratedFolder};
use typedef_schema::MinorVersionTable;

pub const PROTOCOL: &str = "./protocol.generated.js";

#[must_use]
pub fn load_major(name: &str, major: u16) -> MinorVersionTable<'static, Definition> {
    generated::load_major(Path::new(env!("PROTOCOLS")).join(name), major)
}

#[must_use]
pub fn create_typescript(package: &'static str) -> GeneratedFolder {
    GeneratedFolder::create_typescript(Path::new(env!("GREYBEL_TS")).join(package), package)
}

#[must_use]
pub fn create_app_typescript(app: &str, package: &'static str) -> GeneratedFolder {
    GeneratedFolder::create_typescript(Path::new(env!("APPS_TS")).join(app), package)
}

#[must_use]
pub fn create_csharp(folder: &str, package: &'static str) -> GeneratedFolder {
    GeneratedFolder::create_csharp(Path::new(env!("GREYBEL_DOTNET")).join(folder), package)
}
