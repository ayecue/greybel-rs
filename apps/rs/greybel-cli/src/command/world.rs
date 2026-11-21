//! Locates and resets the simulated worlds that the daemon of this machine runs for the runtimes of this machine.

use clap::{Args, Subcommand};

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
            WorldAction::Locate { seed, world } => {
                let worlds = world.world_service()?;
                let endpoint = runtime
                    .block_on(worlds.endpoint(&seed))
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
