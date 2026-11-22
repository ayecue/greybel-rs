//! Accepts loopback connections to one world and counts them for the idle timeout.

use std::fs::File;
use std::future::pending;
use std::io::{self, Write};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use duplex_driver_stdio::StreamDriver;
use greybel_daemon_client::TaskReporter;
use greyhack_world::{DatabaseOpen, PlayerOptions, World};
use greyhack_world_core::{Database, WorldError};
use greyhack_world_operations::WorldServer;
use scheduler::{Clock, TokioScheduler};
use tokio::io::AsyncReadExt;
use tokio::net::TcpListener;
use tokio::sync::Notify;

use crate::options::{Lifetime, ServeOptions};
use crate::protocol::ResetFailure;
use crate::store::WorldStore;
use crate::world_host::{WorldGeneration, WorldHost, WorldSource};

#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error("{0}")]
    Open(#[from] OpenError),
    #[error("port {port} can't be used: {source}")]
    Bind {
        port: u16,
        #[source]
        source: io::Error,
    },
    #[error("{0}")]
    LocalAddress(#[source] io::Error),
    #[error("{0}")]
    Output(#[source] io::Error),
    #[error("{0}")]
    Save(#[source] WorldError),
}

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("{0}")]
    World(#[from] WorldError),
    #[error("{} can't be opened: {source}", path.display())]
    Database {
        path: PathBuf,
        #[source]
        source: WorldError,
    },
}

/// The world of a machine's world server: the seed's saved world in the worlds folder, a `--database` file, or a
/// world in memory.
struct MachineWorldSource {
    options: ServeOptions,
    /// Folder the world is saved in, with the lock of its saved world.
    store: Option<(WorldStore, File)>,
}

impl WorldSource for MachineWorldSource {
    /// Does not reset a `--database` world.
    fn regenerate(&self) -> WorldGeneration<'_> {
        Box::pin(async move {
            if self.options.database.is_some() {
                return Err(ResetFailure::Persistent);
            }

            match &self.store {
                Some((store, _)) => store
                    .regenerate(&self.options.seed, LoopbackWorldServer::clock())
                    .await
                    .map_err(|error| error.to_string()),
                None => LoopbackWorldServer::generate(&self.options)
                    .await
                    .map_err(|error| error.to_string()),
            }
            .map_err(|message| ResetFailure::Generation { message })
        })
    }

    fn finish_reset(&self) {
        if let Some((store, _)) = &self.store
            && let Some(file) = store.file_of(&self.options.seed)
        {
            store.remove_stale(&self.options.seed, &file);
        }
    }
}

/// A machine's world server: the [`WorldHost`] of one seed on a loopback port, which stops after an idle timeout.
pub struct LoopbackWorldServer {
    options: ServeOptions,
    host: Rc<WorldHost<TokioScheduler>>,
    /// Wakes the idle timer when a connection opens or ends.
    activity: Rc<Notify>,
}

impl LoopbackWorldServer {
    /// The pause after a failed accept, such as when the process has no file descriptor left, so the loop yields.
    const ACCEPT_RETRY: std::time::Duration = std::time::Duration::from_millis(100);

    /// Listens on `options.port` of the loopback address, opens the world, and serves until the server's lifetime
    /// ends or the daemon that supervises it stops it. Reports the address to that daemon with `Ready`; an
    /// unsupervised server prints the port on the first output line. Saves a database world before returning.
    ///
    /// The port is bound before the world opens, so of two servers started at the same time on the same port, one
    /// fails fast.
    ///
    /// # Errors
    ///
    /// Returns failures to bind the port, open or save the world, or print the port.
    pub async fn serve(options: ServeOptions) -> Result<(), ServeError> {
        let listener = TcpListener::bind(("127.0.0.1", options.port))
            .await
            .map_err(|source| ServeError::Bind {
                port: options.port,
                source,
            })?;
        let port = listener
            .local_addr()
            .map_err(ServeError::LocalAddress)?
            .port();
        let (world, store) = Self::open(&options).await?;
        let activity = Rc::new(Notify::new());
        let host = WorldHost::new(
            options.seed.clone(),
            world,
            Box::new(MachineWorldSource {
                options: options.clone(),
                store,
            }),
            TokioScheduler::new(),
            Box::new({
                let activity = Rc::clone(&activity);

                move || activity.notify_waiters()
            }),
        );
        let host = Rc::new(Self {
            options,
            host,
            activity,
        });
        let reporter = TaskReporter::<StreamDriver>::has_supervisor()
            .then(|| TaskReporter::from_env(&StreamDriver::from_stdio()));

        if let Some(reporter) = &reporter {
            reporter.ready(Some(&format!("127.0.0.1:{port}")));
        } else {
            let mut stdout = io::stdout();

            writeln!(stdout, "{port}")
                .and_then(|()| stdout.flush())
                .map_err(ServeError::Output)?;
        }

        let stop = async {
            match &reporter {
                Some(reporter) => reporter.stop_request().await,
                None => pending().await,
            }
        };

        let accepts = async {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    tokio::time::sleep(Self::ACCEPT_RETRY).await;

                    continue;
                };

                if let Ok(transport) = StreamDriver::from_tcp(stream) {
                    host.host.attach(&transport);
                }
            }
        };

        tokio::select! {
            () = accepts => {}
            () = host.end(reporter.is_some()) => {}
            () = stop => {}
        }

        host.host.world().save().await.map_err(ServeError::Save)
    }

    /// Ends with the server's lifetime; a supervised server's standard input carries the task protocol, so it has
    /// no input lifetime.
    async fn end(&self, is_supervised: bool) {
        match self.options.lifetime() {
            Lifetime::Input if is_supervised => pending().await,
            Lifetime::Input => {
                let mut input = tokio::io::stdin();
                let mut buffer = [0; 64];

                while input.read(&mut buffer).await.is_ok_and(|count| count > 0) {}
            }
            Lifetime::Idle(timeout) => self.idle(timeout).await,
            Lifetime::Endless => pending().await,
        }
    }

    async fn idle(&self, timeout: Duration) {
        loop {
            let activity = self.activity.notified();
            let mut activity = std::pin::pin!(activity);

            activity.as_mut().enable();
            if self.host.connection_count() > 0 {
                activity.await;
                continue;
            }

            tokio::select! {
                () = tokio::time::sleep(timeout) => return,
                () = activity => {}
            }
        }
    }

    async fn generate(options: &ServeOptions) -> Result<WorldServer, WorldError> {
        let world = World::from_seed(&options.seed, &PlayerOptions::default()).await?;

        WorldServer::new(world, Self::clock()).await
    }

    /// Opens the world: the seed's saved world in the worlds folder, a `--database` file, or with `--memory` a
    /// memory-only world. With a worlds folder that can't be used, the world is in memory only.
    async fn open(
        options: &ServeOptions,
    ) -> Result<(WorldServer, Option<(WorldStore, File)>), OpenError> {
        if options.memory {
            return Ok((Self::generate(options).await?, None));
        }

        if let Some(path) = &options.database {
            return Ok((Self::open_database(path, options).await?, None));
        }

        let Some(folder) = options.worlds.clone().or_else(WorldStore::default_folder) else {
            eprintln!("no data folder is known, so the world stays in memory");

            return Ok((Self::generate(options).await?, None));
        };
        let store = WorldStore::new(folder);

        match store.open(&options.seed, Self::clock()).await {
            Ok(world) => Ok((world.server, Some((store, world.lock)))),
            Err(error) => {
                eprintln!("{error}, so the world stays in memory");

                Ok((Self::generate(options).await?, None))
            }
        }
    }

    /// Loads the world of the database at `path`, or generates it there when the file doesn't exist.
    async fn open_database(
        path: &std::path::Path,
        options: &ServeOptions,
    ) -> Result<WorldServer, OpenError> {
        let exists = path.exists();
        let database = Database::open(&path.to_string_lossy())
            .await
            .map_err(|error| OpenError::Database {
                path: path.to_owned(),
                source: WorldError::from(error),
            })?;

        if exists {
            return Ok(WorldServer::open(database, Self::clock()).await?);
        }

        let world = World::from_seed(&options.seed, &PlayerOptions::default()).await?;

        Ok(WorldServer::with_database(world, database, Self::clock()).await?)
    }

    fn clock() -> Rc<dyn Clock> {
        Rc::new(TokioScheduler::new())
    }
}
