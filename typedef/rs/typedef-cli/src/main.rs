use std::process::ExitCode;

use clap::Parser;
use typedef_cli::{HistoryCommand, HistoryRunner, SchemaRootTable};
use typedef_schema::Schema;

/// Record the versions of schema models.
#[derive(Parser)]
#[command(name = "typedef", version)]
struct TypedefCli {
    #[command(subcommand)]
    command: HistoryCommand,
    #[command(flatten)]
    roots: SchemaRootTable,
}

impl TypedefCli {
    fn run(self) -> ExitCode {
        let (operation, folders) = match self.command.into_operation() {
            Ok(operation) => operation,
            Err(error) => {
                eprintln!("{error}");

                return ExitCode::FAILURE;
            }
        };
        let mut library = self.roots.create_library(&folders);
        let mut runner = HistoryRunner::<Schema>::new(&mut library);
        let mut code = ExitCode::SUCCESS;

        for folder in &folders {
            if let Err(error) = runner.run(operation.clone(), folder) {
                eprintln!("{error}");
                code = ExitCode::FAILURE;
            }
        }

        code
    }
}

fn main() -> ExitCode {
    TypedefCli::parse().run()
}
