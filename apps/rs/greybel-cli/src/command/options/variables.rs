use std::collections::BTreeMap;
use std::path::PathBuf;

use clap::Args;
use greybel_project::VariableFile;

use crate::report::Failure;

/// Values `#envar` reads, from `NAME=value` files and assignments on the command line, as greybel-js reads them,
/// after those of the project's `greybel.json`.
#[derive(Debug, Clone, Default, Args)]
pub struct VariableOptions {
    /// Read files with one `NAME=value` assignment per line; lines starting with `#` are comments.
    #[arg(long = "env-files", value_name = "FILE", num_args = 1..)]
    pub files: Vec<PathBuf>,
    /// Apply these `NAME=value` assignments after all environment files.
    #[arg(long = "env-vars", value_name = "VAR", num_args = 1..)]
    pub assignments: Vec<String>,
}

impl VariableOptions {
    /// Adds the files' values in their order, then the assignments, to `values`, a project's; a later value of a
    /// name replaces an earlier one.
    pub fn apply(&self, values: &mut BTreeMap<String, String>) -> Result<(), Failure> {
        for file in &self.files {
            let content = std::fs::read_to_string(file).map_err(|error| {
                Failure::input(format!(
                    "Can't read the environment variables in {}: {error}",
                    file.display()
                ))
            })?;

            VariableFile::new(&content).insert_into(values);
        }

        for assignment in &self.assignments {
            VariableFile::new(assignment).insert_into(values);
        }

        Ok(())
    }
}
