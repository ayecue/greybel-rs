//! In-memory MCP client for server tests.

pub mod code;
pub mod project;
pub mod session;
pub mod setup;
pub mod skills;

use std::collections::VecDeque;

use greybel_mcp::{RuntimeEnvironment, Server, ServerOptions};
use greybel_runtime_client::{RuntimeWorld, WorldServerCommand, WorldService};
use greybel_test_support::daemon::programs::TestProgramFolder;
use rmcp::ServiceExt as _;
use serde_json::{Value, json};
use tokio::io::{
    AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, Lines, ReadHalf, WriteHalf,
};
use tokio::task::LocalSet;

/// Server options with game integration disabled; the test daemon supplies runtimes and world servers that persist
/// under the test folder.
pub fn options() -> ServerOptions {
    let programs = TestProgramFolder::get();
    let launcher = programs.launcher();
    let worlds = programs
        .folder()
        .join(format!("worlds-{}", launcher.access().port));
    let world = WorldService::new(
        launcher.access().clone(),
        launcher.command().clone(),
        WorldServerCommand::new(
            programs.program("greyhack-world-server"),
            Vec::<String>::new(),
        )
        .with_worlds(Some(worlds)),
        TestProgramFolder::IDLE_TIMEOUT,
    );

    ServerOptions {
        allow_game: false,
        port: 7777,
        runtime: RuntimeEnvironment {
            launcher,
            world: RuntimeWorld::Service(world),
        },
        release_check: None,
    }
}

/// Line-delimited JSON-RPC client for an in-memory MCP server.
pub struct Client {
    writer: WriteHalf<DuplexStream>,
    lines: Lines<BufReader<ReadHalf<DuplexStream>>>,
    next_id: u64,
    /// Results for the server's elicitation requests, in order; a client with none declares no elicitation support.
    elicitation_results: VecDeque<Value>,
    /// The messages of the server's elicitation requests.
    pub elicitation_messages: Vec<String>,
}

impl Client {
    /// Starts a server with `options`, connects an in-memory transport, and performs the initialize handshake.
    pub async fn connect(options: ServerOptions) -> Self {
        Self::connect_with_elicitation(options, Vec::new()).await
    }

    /// Connects like [`Self::connect`] with elicitation support and returns `results` to the server's elicitation
    /// requests in order.
    pub async fn connect_with_elicitation(options: ServerOptions, results: Vec<Value>) -> Self {
        let (client, server) = tokio::io::duplex(1 << 20);

        tokio::task::spawn_local(async move {
            let service = Server::new(options)
                .serve(tokio::io::split(server))
                .await
                .expect("the server starts");
            let _ = service.waiting().await;
        });

        let (reader, writer) = tokio::io::split(client);
        let mut client = Self {
            writer,
            lines: BufReader::new(reader).lines(),
            next_id: 1,
            elicitation_results: results.into(),
            elicitation_messages: Vec::new(),
        };
        let capabilities = if client.elicitation_results.is_empty() {
            json!({})
        } else {
            json!({ "elicitation": { "form": {} } })
        };

        client
            .request(
                "initialize",
                json!({
                    "protocolVersion": "2025-06-18",
                    "capabilities": capabilities,
                    "clientInfo": { "name": "test", "version": "0" }
                }),
            )
            .await;
        client
            .send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .await;

        client
    }

    async fn send(&mut self, message: &Value) {
        let mut line = message.to_string();

        line.push('\n');
        self.writer
            .write_all(line.as_bytes())
            .await
            .expect("the server reads");
    }

    /// Sends `method` with `params` and waits for its matching result.
    pub async fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;

        self.next_id += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
            .await;

        loop {
            let line = self
                .lines
                .next_line()
                .await
                .expect("the server writes")
                .expect("a response");
            let message: Value = serde_json::from_str(&line).expect("JSON");

            if message["method"] == "elicitation/create" {
                self.elicitation_messages.push(
                    message["params"]["message"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                );

                let result = self
                    .elicitation_results
                    .pop_front()
                    .unwrap_or_else(|| json!({ "action": "decline" }));

                self.send(&json!({ "jsonrpc": "2.0", "id": message["id"], "result": result }))
                    .await;
            } else if message["id"] == id {
                return message["result"].clone();
            }
        }
    }

    pub async fn call_result(&mut self, name: &str, arguments: Value) -> Value {
        self.request(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        )
        .await
    }

    /// Calls tool `name` with `arguments` and returns its first text content and `isError` flag.
    pub async fn call(&mut self, name: &str, arguments: Value) -> (String, bool) {
        let result = self.call_result(name, arguments).await;

        Self::text_of(&result)
    }

    /// Calls tool `name` like [`Self::call`] with the progress token `token`, so the server may send progress
    /// notifications.
    pub async fn call_with_progress(
        &mut self,
        name: &str,
        arguments: Value,
        token: u64,
    ) -> (String, bool) {
        let result = self
            .request(
                "tools/call",
                json!({ "name": name, "arguments": arguments, "_meta": { "progressToken": token } }),
            )
            .await;

        Self::text_of(&result)
    }

    fn text_of(result: &Value) -> (String, bool) {
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_owned();

        (text, result["isError"] == true)
    }

    /// Returns the tools of `tools/list`.
    pub async fn tools(&mut self) -> Vec<Value> {
        let result = self.request("tools/list", json!({})).await;

        result["tools"].as_array().expect("tools").clone()
    }

    /// Returns tool names from `tools/list`.
    pub async fn tool_names(&mut self) -> Vec<String> {
        self.tools()
            .await
            .iter()
            .map(|tool| tool["name"].as_str().expect("a name").to_owned())
            .collect()
    }
}

/// Runs `future` on a current-thread Tokio runtime and `LocalSet`.
pub fn run<F: Future>(future: F) -> F::Output {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Tokio's runtime builds");

    LocalSet::new().block_on(&runtime, future)
}
