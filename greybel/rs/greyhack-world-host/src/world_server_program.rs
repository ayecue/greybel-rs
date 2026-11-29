use std::process::ExitCode;

use clap::{Args, Subcommand};
use tokio::task::LocalSet;

use crate::store::WorldStore;
use crate::{LoopbackWorldServer, ServeOptions, WorldListEntry};

#[derive(Debug, Args)]
pub struct WorldServerProgram {
    #[command(flatten)]
    options: ServeOptions,
    #[command(subcommand)]
    action: Option<WorldAction>,
}

#[derive(Debug, Subcommand)]
enum WorldAction {
    /// Lists or deletes saved worlds without starting a server.
    Worlds {
        #[command(subcommand)]
        action: WorldsAction,
    },
}

#[derive(Debug, Subcommand)]
enum WorldsAction {
    /// Lists the saved worlds of the worlds folder.
    List {
        /// Writes the saved worlds as a JSON array.
        #[arg(long)]
        json: bool,
    },
    /// Deletes a seed's saved world when no server uses it.
    Delete {
        /// Seed of the saved world.
        #[arg(long)]
        seed: String,
    },
}

impl WorldServerProgram {
    pub fn run(self) -> ExitCode {
        let result = match self.action {
            Some(WorldAction::Worlds { action }) => Self::run_admin(&self.options, action),
            None => Self::serve(self.options),
        };

        match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");

                ExitCode::FAILURE
            }
        }
    }

    fn serve(options: ServeOptions) -> Result<(), String> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| error.to_string())?;

        LocalSet::new()
            .block_on(&runtime, LoopbackWorldServer::serve(options))
            .map_err(|error| error.to_string())
    }

    fn run_admin(options: &ServeOptions, action: WorldsAction) -> Result<(), String> {
        let folder = options
            .worlds
            .clone()
            .or_else(WorldStore::resolve_default_folder)
            .ok_or_else(|| "no worlds folder is known; pass --worlds".to_owned())?;
        let store = WorldStore::new(folder);

        match action {
            WorldsAction::List { json } => {
                let entries = store.list().map_err(|error| error.to_string())?;

                if json {
                    println!("{}", WorldListEntry::write_json(&entries));
                } else {
                    for entry in entries {
                        println!(
                            "{}\t{}\t{}\t{}\t{}\t{}",
                            entry.seed,
                            entry.file,
                            entry.size,
                            entry.created,
                            entry.last_used,
                            entry.is_readable
                        );
                    }
                }

                Ok(())
            }
            WorldsAction::Delete { seed } => {
                store.delete(&seed).map_err(|error| error.to_string())?;
                println!("The saved world of seed \"{seed}\" was deleted.");

                Ok(())
            }
        }
    }
}
