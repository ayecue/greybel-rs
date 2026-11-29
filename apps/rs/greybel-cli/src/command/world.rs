use clap::{Args, Subcommand};
use greybel_runtime_client::{WorldListEntry, WorldServiceFailure, WorldSize};

use super::CommandRuntime;
use super::options::WorldOptions;
use crate::report::Failure;

#[derive(Debug, Args)]
pub struct WorldCommand {
    #[command(subcommand)]
    action: WorldAction,
}

#[derive(Debug, Subcommand)]
enum WorldAction {
    /// Lists the saved worlds of this machine's daemon and marks running world servers.
    List {
        /// Writes the saved worlds as a JSON array.
        #[arg(long)]
        json: bool,
        #[command(flatten)]
        world: WorldOptions,
    },
    /// Deletes a seed's saved world.
    Delete {
        /// Seed of the saved world.
        #[arg(long)]
        seed: String,
        /// Stops the seed's running world server first, interrupting programs running in it.
        #[arg(long)]
        stop: bool,
        #[command(flatten)]
        world: WorldOptions,
    },
    /// Prints the address of a seed's world server of this machine's daemon, which starts it if absent.
    Locate {
        /// Seed of the world.
        #[arg(long, default_value = "test")]
        seed: String,
        #[command(flatten)]
        world: WorldOptions,
    },
    /// Regenerates a seed's world of this machine's daemon, interrupting programs running in it.
    Reset {
        /// Seed of the world.
        #[arg(long, default_value = "test")]
        seed: String,
        #[command(flatten)]
        world: WorldOptions,
    },
}

impl WorldCommand {
    pub fn run(self, runtime: &CommandRuntime) -> Result<(), Failure> {
        match self.action {
            WorldAction::List { json, world } => {
                let worlds = world.world_service()?;
                let descriptions = runtime
                    .block_on(worlds.list())
                    .map_err(|failure| Failure::new("World error", failure.to_string()))?;

                if json {
                    let entries: Vec<WorldListEntry> = descriptions
                        .into_iter()
                        .map(|description| description.entry)
                        .collect();

                    println!("{}", WorldListEntry::write_json(&entries));
                } else {
                    println!("SEED\tSIZE\tLAST USED\tRUNNING\tFILE");
                    for description in descriptions {
                        let entry = description.entry;

                        println!(
                            "{}\t{}\t{}\t{}\t{}",
                            entry.seed,
                            WorldSize::new(entry.size),
                            entry.last_used,
                            if description.is_running { "yes" } else { "no" },
                            entry.file
                        );
                    }
                }

                Ok(())
            }
            WorldAction::Delete { seed, stop, world } => {
                let worlds = world.world_service()?;
                let result = runtime.block_on(worlds.delete(&seed, stop));

                if let Err(failure) = result {
                    let hint = if matches!(&failure, WorldServiceFailure::WorldServerActive { .. })
                    {
                        " Pass --stop to stop the world server first."
                    } else {
                        ""
                    };

                    return Err(Failure::new("World error", format!("{failure}.{hint}")));
                }

                println!("The saved world of seed \"{seed}\" was deleted.");

                Ok(())
            }
            WorldAction::Locate { seed, world } => {
                let worlds = world.world_service()?;
                let endpoint = runtime
                    .block_on(worlds.resolve_endpoint(&seed))
                    .map_err(|failure| Failure::new("World error", failure.to_string()))?;

                println!("{endpoint}");

                Ok(())
            }
            WorldAction::Reset { seed, world } => {
                let worlds = world.world_service()?;

                runtime
                    .block_on(worlds.reset(&seed))
                    .map_err(|failure| Failure::new("World error", failure.to_string()))?;
                println!("The world of seed \"{seed}\" was generated again.");

                Ok(())
            }
        }
    }
}
