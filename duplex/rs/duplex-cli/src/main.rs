use std::path::Path;
use std::process::ExitCode;

use clap::Parser;
use duplex_protocol::Definition;
use typedef_cli::{HistoryCommand, HistoryRunner, SchemaRootTable};
use typedef_schema::{Schema, VersionedDefinition};

/// Records the versions of each folder's `model.protocol` or `model.schema` in its `.history`.
#[derive(Parser)]
#[command(name = "duplex", version)]
struct DuplexCli {
    #[command(subcommand)]
    command: HistoryCommand,
    #[command(flatten)]
    roots: SchemaRootTable,
}

impl DuplexCli {
    fn run(self) -> ExitCode {
        let (operation, folders) = match self.command.into_operation() {
            Ok(operation) => operation,
            Err(error) => {
                eprintln!("{error}");

                return ExitCode::FAILURE;
            }
        };
        let mut library = self.roots.create_library(&folders);
        let mut code = ExitCode::SUCCESS;

        for folder in &folders {
            let result = if Self::has_protocol(folder) {
                HistoryRunner::<Definition>::new(&mut library).run(operation.clone(), folder)
            } else {
                HistoryRunner::<Schema>::new(&mut library).run(operation.clone(), folder)
            };

            if let Err(error) = result {
                eprintln!("{error}");
                code = ExitCode::FAILURE;
            }
        }

        code
    }

    fn has_protocol(folder: &Path) -> bool {
        std::fs::read_dir(folder).is_ok_and(|entries| {
            entries.flatten().any(|entry| {
                entry
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == Definition::EXTENSION)
            })
        })
    }
}

fn main() -> ExitCode {
    DuplexCli::parse().run()
}
