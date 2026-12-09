use std::path::PathBuf;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use clap::{Args, Subcommand};
use greybel_doctor::{DataFolderRole, DoctorOptions};
use greybel_mcp::{RuntimeEnvironment, Server, ServerOptions};
use greybel_toolchain::ToolchainName;
use greyhack_setup::Platform;
use rmcp::model::{CallToolResult, ContentBlock};

use super::CommandRuntime;
use super::options::{DaemonOptions, MessageHook, WorldOptions};
use crate::report::Failure;

#[derive(Debug, Args)]
pub struct McpCommand {
    #[command(subcommand)]
    action: Option<McpAction>,
    /// Enables MCP program execution and file imports through Grey Hack's message hook, plus BepInEx, message-hook,
    /// and port setup.
    #[arg(long = "allow-game", global = true)]
    allow_game: bool,
    #[command(flatten)]
    message_hook: MessageHook,
    #[command(flatten)]
    world: WorldOptions,
}

#[derive(Debug, Subcommand)]
enum McpAction {
    /// Calls one MCP tool without an MCP client.
    Call(McpCallCommand),
}

#[derive(Debug, Args)]
struct McpCallCommand {
    /// Tool name, such as `run` or `api_search`.
    tool: String,
    /// JSON object of arguments, a JSON file path, or `@FILE`; default `{}`.
    #[arg(default_value = "{}")]
    arguments: String,
    /// Saves image results in this folder instead of only listing them.
    #[arg(long)]
    image_folder: Option<PathBuf>,
}

impl McpCommand {
    pub fn run(self, runtime: &CommandRuntime) -> Result<(), Failure> {
        let options = self.create_options()?;

        match self.action {
            Some(McpAction::Call(call)) => runtime.block_on(call.run(options)),
            None => runtime
                .block_on(Server::new(options).serve_stdio())
                .map_err(|message| Failure::new("MCP error", message)),
        }
    }

    fn create_options(&self) -> Result<ServerOptions, Failure> {
        let mut doctor = DoctorOptions {
            program_folder: Some(DaemonOptions::find_program_folder()?),
            daemon_port: self.world.daemon.daemon_port,
            ..DoctorOptions::new(
                Some(ToolchainName::current()),
                Platform::detect().map_err(|error| Failure::new("MCP error", error))?,
            )
        };

        if let Some(worlds) = &self.world.worlds {
            doctor.select_flag_folder(DataFolderRole::Worlds, worlds, "--worlds");
        }

        Ok(ServerOptions {
            allow_game: self.allow_game,
            port: self.message_hook.port,
            version: ToolchainName::current(),
            runtime: RuntimeEnvironment {
                launcher: self.world.launcher()?,
                world: self.world.runtime_world()?,
            },
            doctor,
        })
    }
}

impl McpCallCommand {
    async fn run(self, options: ServerOptions) -> Result<(), Failure> {
        let arguments = self.read_arguments()?;
        let result = Server::new(options)
            .call_once(self.tool.clone(), arguments)
            .await
            .map_err(|message| Failure::new("MCP error", message))?;
        let is_error = result.is_error.unwrap_or(false);

        self.print_result(result)?;

        if is_error {
            Err(Failure::new(
                "MCP tool error",
                format!("{} reported an error.", self.tool),
            ))
        } else {
            Ok(())
        }
    }

    fn read_arguments(&self) -> Result<serde_json::Map<String, serde_json::Value>, Failure> {
        let path = self
            .arguments
            .strip_prefix('@')
            .map(PathBuf::from)
            .or_else(|| {
                let path = PathBuf::from(&self.arguments);

                path.is_file().then_some(path)
            });
        let text = match path {
            Some(path) => std::fs::read_to_string(&path).map_err(|error| {
                Failure::from_input(format!("{} can't be read: {error}", path.display()))
            })?,
            None => self.arguments.clone(),
        };
        let value: serde_json::Value = serde_json::from_str(&text).map_err(|error| {
            Failure::from_input(format!("The tool arguments must be a JSON object: {error}"))
        })?;

        value.as_object().cloned().ok_or_else(|| {
            Failure::from_input("The tool arguments must be a JSON object, not another JSON value.")
        })
    }

    fn print_result(&self, result: CallToolResult) -> Result<(), Failure> {
        if result.content.is_empty()
            && let Some(content) = result.structured_content
        {
            println!(
                "{}",
                serde_json::to_string_pretty(&content)
                    .map_err(|error| Failure::new("MCP error", error))?
            );
        }

        let mut image_index = 0;

        for content in result.content {
            match content {
                ContentBlock::Text(text) => println!("{}", text.text),
                ContentBlock::Image(image) => {
                    image_index += 1;
                    self.print_image(image_index, &image.data, &image.mime_type)?;
                }
                other => println!(
                    "{}",
                    serde_json::to_string(&other)
                        .map_err(|error| Failure::new("MCP error", error))?
                ),
            }
        }

        Ok(())
    }

    fn print_image(&self, index: usize, data: &str, mime_type: &str) -> Result<(), Failure> {
        let bytes = STANDARD.decode(data).map_err(|error| {
            Failure::new(
                "MCP error",
                format!("Image {index} isn't valid base64: {error}"),
            )
        })?;
        let Some(folder) = &self.image_folder else {
            println!("Image {index}: {mime_type}, {} bytes.", bytes.len());

            return Ok(());
        };

        std::fs::create_dir_all(folder).map_err(|error| {
            Failure::new(
                "MCP error",
                format!("{} can't be created: {error}", folder.display()),
            )
        })?;

        let extension = match mime_type {
            "image/jpeg" => "jpg",
            _ => "png",
        };
        let path = folder.join(format!("image-{index}.{extension}"));

        std::fs::write(&path, &bytes).map_err(|error| {
            Failure::new(
                "MCP error",
                format!("{} can't be written: {error}", path.display()),
            )
        })?;

        println!("Saved image {index} to {}.", path.display());

        Ok(())
    }
}
