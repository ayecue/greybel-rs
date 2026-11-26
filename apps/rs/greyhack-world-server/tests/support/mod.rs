pub mod store;

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use duplex_core::{Channel, ChannelOptions};
use duplex_driver_stdio::StreamDriver;
use greybel_daemon_client::{DaemonClient, DaemonCommand};
use greybel_daemon_server::{DaemonAccess, NativeDaemon, NativeOptions};
use greybel_runtime_client::{WorldServerCommand, WorldService, WorldServiceFailure};
use greybel_test_support::interpreter::{create_inline_provider, create_snapshot_options};
use greyhack_world::PlayerOptions;
use greyscript_intrinsics::{GreyHackInterpreter, ServerConnection};
use tokio::net::TcpStream;

pub struct GameServerProcess {
    child: Child,
    port: u16,
}

impl GameServerProcess {
    pub fn start() -> Self {
        Self::start_with(&["--memory"], Stdio::inherit())
    }

    pub fn start_with(arguments: &[&str], stderr: Stdio) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_greyhack-world-server"))
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(stderr)
            .spawn()
            .expect("the game server starts");
        let mut line = String::new();

        BufReader::new(child.stdout.as_mut().expect("its output"))
            .read_line(&mut line)
            .expect("it prints its port");

        Self {
            port: line.trim().parse().expect("a port"),
            child,
        }
    }

    pub fn stop(mut self) -> String {
        drop(self.child.stdin.take());

        let mut error = String::new();

        if let Some(stderr) = self.child.stderr.as_mut() {
            std::io::Read::read_to_string(stderr, &mut error).expect("the error output is read");
        }

        let _ = self.child.wait();

        error
    }

    pub async fn connect(&self) -> ServerConnection {
        let stream = TcpStream::connect(("127.0.0.1", self.port))
            .await
            .expect("the game server accepts");

        ServerConnection::new(Channel::new(
            &StreamDriver::from_tcp(stream).expect("the connection is set up"),
            ChannelOptions::default(),
        ))
    }
}

impl Drop for GameServerProcess {
    fn drop(&mut self) {
        drop(self.child.stdin.take());

        let _ = self.child.wait();
    }
}

pub const IDLE: Duration = Duration::from_secs(2);

pub const EVENT_LIMIT: Duration = Duration::from_secs(60);

/// Query the daemon because connecting to the world server restarts its idle timeout.
pub async fn wait_for_shutdown(world: &WorldService) {
    let client = DaemonClient::connect(world.daemon().0)
        .await
        .expect("connects to the daemon");

    loop {
        let tasks = client.list().await.expect("lists the daemon's tasks");

        if !tasks
            .iter()
            .any(|task| task.service.is_some() && task.end.is_none())
        {
            return;
        }

        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

pub fn find_unused_port() -> u16 {
    std::net::TcpListener::bind(("127.0.0.1", 0))
        .and_then(|listener| listener.local_addr())
        .expect("a free port is found")
        .port()
}

pub fn create_worlds_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "greyhack-world-server-test-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);

    std::fs::create_dir_all(&folder).expect("the worlds folder is created");

    folder
}

pub async fn start_shared_world(idle_timeout: Duration, worlds: &Path) -> WorldService {
    let port = find_unused_port();
    let access = DaemonAccess {
        port,
        token_file: std::env::temp_dir().join(format!(
            "greyhack-world-server-test-{}-{port}.token",
            std::process::id()
        )),
    };
    let program = PathBuf::from(env!("CARGO_BIN_EXE_greyhack-world-server"));
    let options = NativeOptions {
        access: access.clone(),
        idle_timeout: None,
        program_folder: program.parent().expect("the program's folder").to_owned(),
        toolchains: None,
        version: "test".to_owned(),
    };

    tokio::task::spawn_local(async move {
        let _ = NativeDaemon::serve(options).await;
    });

    while DaemonClient::connect(&access).await.is_err() {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    WorldService::new(
        access,
        DaemonCommand::new(
            "greybel-daemon-is-running",
            Vec::<String>::new(),
            Duration::ZERO,
        ),
        WorldServerCommand::new(&program, Vec::<String>::new())
            .with_worlds(Some(worlds.to_owned())),
        idle_timeout,
    )
}

pub async fn connect(
    world: &WorldService,
    seed: &str,
) -> Result<ServerConnection, WorldServiceFailure> {
    let address = world.resolve_endpoint(seed).await?;
    let stream =
        TcpStream::connect(&address)
            .await
            .map_err(|_| WorldServiceFailure::Unresponsive {
                address: address.clone(),
            })?;
    let transport = StreamDriver::from_tcp(stream)
        .map_err(|_| WorldServiceFailure::Unresponsive { address })?;

    Ok(ServerConnection::new(Channel::new(
        &transport,
        ChannelOptions::default(),
    )))
}

pub async fn run(server: &ServerConnection, code: &str) -> String {
    let (lines, options) = create_snapshot_options();
    let mut program = GreyHackInterpreter::start(
        server,
        &PlayerOptions::default().user,
        options,
        create_inline_provider(code),
    )
    .await
    .expect("the program starts");

    program.run().await.expect("the program runs to its end");

    lines.text()
}
