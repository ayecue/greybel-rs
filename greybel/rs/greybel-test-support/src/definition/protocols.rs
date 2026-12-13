use std::path::Path;

use duplex_test_support::generation::{self, Definition, OutputFolder};
use typedef_schema::MinorVersionTable;

#[must_use]
pub fn load_major(name: &str, major: u16) -> MinorVersionTable<'static, Definition> {
    generation::load_major(Path::new(env!("PROTOCOLS")).join(name), major)
}

#[must_use]
pub fn create_typescript(package: &'static str) -> OutputFolder {
    OutputFolder::create_typescript(Path::new(env!("GREYBEL_TS")).join(package), package)
}

#[must_use]
pub fn create_csharp(folder: &str, package: &'static str) -> OutputFolder {
    OutputFolder::create_csharp(Path::new(env!("GREYBEL_DOTNET")).join(folder), package)
}
