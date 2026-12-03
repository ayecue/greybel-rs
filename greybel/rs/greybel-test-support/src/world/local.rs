use std::cell::RefCell;
use std::rc::Rc;

use duplex_core::{Channel, ChannelOptions};
use futures_util::future::LocalBoxFuture;
use greybel_interpreter::Clock;
use greybel_runtime::{LaunchWorld, WorldFactory};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_operations::WorldServer;
use greyscript_intrinsics::ServerConnection;
use scheduler::Scheduler;

pub struct LocalWorld {
    server: WorldServer,
}

impl LocalWorld {
    pub async fn generate(seed: &str, clock: Rc<dyn Clock>) -> Self {
        let world = World::from_seed(seed, &PlayerOptions::default())
            .await
            .expect("the world generates");
        let server = WorldServer::new(world, clock)
            .await
            .expect("the server restores payments");

        Self { server }
    }

    #[must_use]
    pub fn connect<S: Scheduler>(&self, scheduler: S) -> ServerConnection {
        ServerConnection::new(Channel::new(
            &self.server.connect(scheduler),
            ChannelOptions::default(),
        ))
    }

    #[must_use]
    pub fn connect_on_tokio(&self) -> ServerConnection {
        ServerConnection::new(Channel::new(
            &self.server.connect_on_tokio(),
            ChannelOptions::default(),
        ))
    }
}

pub struct LocalWorldFactory;

impl<S: Scheduler> WorldFactory<S> for LocalWorldFactory {
    fn create(
        &self,
        seed: &str,
        clock: Rc<dyn Clock>,
        scheduler: S,
    ) -> LocalBoxFuture<'static, LaunchWorld> {
        let seed = seed.to_owned();

        Box::pin(async move {
            let world = LocalWorld::generate(&seed, clock).await;

            LaunchWorld {
                connection: world.connect(scheduler),
                guard: Some(Box::new(world)),
            }
        })
    }
}

/// Generates the world of the first launch and connects every later launch to it, as a world server does, so files
/// that one run writes are there for the next.
#[derive(Default)]
pub struct SharedLocalWorldFactory {
    world: Rc<RefCell<Option<Rc<LocalWorld>>>>,
}

impl<S: Scheduler + 'static> WorldFactory<S> for SharedLocalWorldFactory {
    fn create(
        &self,
        seed: &str,
        clock: Rc<dyn Clock>,
        scheduler: S,
    ) -> LocalBoxFuture<'static, LaunchWorld> {
        let seed = seed.to_owned();
        let cell = Rc::clone(&self.world);

        Box::pin(async move {
            let current = cell.borrow().clone();
            let world = match current {
                Some(world) => world,
                None => {
                    let world = Rc::new(LocalWorld::generate(&seed, clock).await);

                    cell.replace(Some(Rc::clone(&world)));

                    world
                }
            };

            LaunchWorld {
                connection: world.connect(scheduler),
                guard: Some(Box::new(world)),
            }
        })
    }
}
