mod debugger;
mod files;
mod inspection;
mod keys;
mod profile;

use std::pin::pin;
use std::rc::Rc;

use files::GameFile;
use futures_util::future::{Either, select};
use greybel_documents::Uri;
use greybel_io::{Echo, Io, Key, PrintOptions};
use greyhack_message_hook_client::protocol::greyhack::TerminalImageRpc;
use greyhack_message_hook_client::protocol::{PLUGIN_VERSION, PROFILE_CAPABILITY_VERSION};
use greyhack_message_hook_client::{
    Breakpoint, Client, ClientOptions, Context, ContextOptions, GreybelNotification, Payload,
    ProfileEntry,
};
use inspection::GameInspection;
use keys::GameKey as _;
use profile::GameProfile;
use typedef_core::Bytes;

use super::binary;
use crate::protocol::{
    Exit, GameCaptureFailure, GameFrame, GameImage, HookVersionNotice, Launch, LaunchFailure,
    LogMessage, ProfileReport, StopReason,
};
use crate::runtime::{CommandQueue, Host, RuntimeState};
use crate::uri::EditorUri as _;

pub(crate) struct GameProgram<'r, H: Host> {
    state: &'r Rc<RuntimeState<H>>,
    commands: &'r mut CommandQueue,
    launch: &'r Launch<'static>,
    provider: H::Provider,
    io: Io,
    inspection: Option<GameInspection>,
    is_profile_enabled: bool,
    profile: Option<GameProfile>,
}

impl<'r, H: Host> GameProgram<'r, H> {
    pub(crate) async fn run(
        state: &'r Rc<RuntimeState<H>>,
        commands: &'r mut CommandQueue,
        launch: &'r Launch<'static>,
        port: u16,
        program_name: &str,
    ) -> Result<Exit, LaunchFailure> {
        let client = Client::connect(ClientOptions::with_port(port))
            .await
            .map_err(|error| {
                LaunchFailure::create_unreachable(format!(
                    "Grey Hack's message hook doesn't respond on port {port}: {error}"
                ))
            })?;
        let mut program = Self {
            state,
            commands,
            launch,
            provider: state.provider(launch),
            io: state.host.io(),
            inspection: None,
            is_profile_enabled: false,
            profile: None,
        };
        let outcome = program.start(&client, program_name).await;

        client.shutdown().await;

        outcome
    }

    async fn start(&mut self, client: &Client, program_name: &str) -> Result<Exit, LaunchFailure> {
        let status = client.health_check().await.map_err(|error| {
            LaunchFailure::create_unreachable(format!(
                "Grey Hack's message hook doesn't respond: {error}"
            ))
        })?;

        if status.plugin_version != PLUGIN_VERSION {
            self.state.host.report_hook_version(&HookVersionNotice {
                version: status.plugin_version.clone(),
                target_version: PLUGIN_VERSION.into(),
            });
        }

        if !status.is_single_player {
            return Err(LaunchFailure::create_unreachable(
                "Grey Hack has no active single-player game; start one to run programs.",
            ));
        }

        self.prepare_profile(client).await;
        self.prepare_capture(client).await;

        let options = self.create_context_options(program_name).await?;
        let context = client.create_context(options).await.map_err(|error| {
            LaunchFailure::create_unreachable(format!(
                "Grey Hack didn't start the program: {error}"
            ))
        })?;

        if let Some(capture) = self.launch.game_capture.as_ref()
            && self.capture_error().is_none()
        {
            match context
                .configure_frames(capture.width, capture.height, capture.frames)
                .await
            {
                Ok(image) => {
                    let _ = self.store_image(&image);
                }
                Err(error) => self.store_capture_error(format!(
                    "Grey Hack could not configure terminal images: {error}"
                )),
            }
        }

        if self.launch.debug && self.launch.stop_on_entry {
            self.state.stop_reason.set(Some(StopReason::Entry));

            let _ = context.set_debug_mode(true).await;
        }

        let exit = self.handle(&context).await;
        let _ = context.dispose().await;

        Ok(exit)
    }

    async fn prepare_profile(&mut self, client: &Client) {
        if !self.launch.profile.unwrap_or(false) {
            return;
        }

        self.is_profile_enabled = match client.profile_capability().await {
            Ok(capability) => capability.version >= PROFILE_CAPABILITY_VERSION,
            Err(_) => false,
        };

        if !self.is_profile_enabled {
            self.report_message(format!(
                "In-game profiling needs message hook profile support version {PROFILE_CAPABILITY_VERSION}; update it. The program will run without a profile."
            ));
        }
    }

    fn report_message(&self, text: String) {
        self.state.host.report_log(&LogMessage {
            text: text.into(),
            location: None,
        });
    }

    async fn prepare_capture(&self, client: &Client) {
        if self.launch.game_capture.is_none() {
            return;
        }

        let failure = match client.terminal_image_capability().await {
            Ok(capability) if capability.version < 1 || !capability.graphics_available => {
                Some("The message hook has no terminal image support; update it.".to_owned())
            }
            Ok(_) => None,
            Err(_) => Some("The message hook has no terminal image support; update it.".to_owned()),
        };

        if let Some(message) = failure {
            self.store_capture_error(message);
        }
    }

    fn capture_error(&self) -> Option<String> {
        match &*self.state.game_image.borrow() {
            Some(Err(message)) => Some(message.clone()),
            _ => None,
        }
    }

    fn store_capture_error(&self, message: String) {
        self.state.game_image.replace(Some(Err(message)));
    }

    fn store_image(&self, image: &TerminalImageRpc<'_>) -> Result<Vec<u8>, String> {
        let result = if image.error_message.is_empty() {
            Ok(image.png.0.clone())
        } else {
            Err(image.error_message.to_string())
        };

        self.state.game_image.replace(Some(result.clone()));

        result
    }

    async fn capture_game_terminal(
        &self,
        context: &Context,
        width: u32,
        height: u32,
    ) -> Result<GameImage, GameCaptureFailure> {
        if let Some(message) = self.capture_error() {
            return Err(GameCaptureFailure::Unavailable { message });
        }

        let result = match context.capture_terminal(width, height).await {
            Ok(image) => self.store_image(&image),
            Err(error) => Err(format!("Grey Hack terminal capture failed: {error}")),
        };

        result
            .map(|png| GameImage { png: Bytes(png) })
            .map_err(|message| {
                self.store_capture_error(message.clone());

                GameCaptureFailure::Unavailable { message }
            })
    }

    async fn create_context_options(
        &mut self,
        program_name: &str,
    ) -> Result<ContextOptions, LaunchFailure> {
        let launch = self.launch;
        let entry = Uri::parse(&launch.entry.to_canonical())
            .map_err(|error| LaunchFailure::create_invalid(error.to_string()))?;
        let binary = binary::build(launch, &self.provider, true).await?;

        if self.is_profile_enabled {
            self.profile =
                Some(GameProfile::new(binary.source_map.clone(), &self.provider, launch).await);
        }

        let binary = binary::name_sources(binary, GameFile::to_game_path);
        let filepath = entry.to_game_path();
        let basepath = match &launch.root {
            Some(root) => Uri::parse(&root.to_canonical())
                .map(|root| root.to_game_path())
                .unwrap_or_default(),
            None => filepath
                .rsplit_once('/')
                .map_or_else(String::new, |(folder, _)| folder.to_owned()),
        };

        Ok(ContextOptions {
            source: binary.code,
            source_map: binary.source_map,
            strict_mode: launch.strict_mode,
            params: launch.params.iter().map(ToString::to_string).collect(),
            filepath,
            basepath,
            program_name: program_name.to_owned(),
            debug_mode: launch.debug,
            breakpoints: self.breakpoints(),
            is_profile_enabled: self.is_profile_enabled,
        })
    }

    fn breakpoints(&self) -> Vec<Breakpoint> {
        let breakpoints = self.state.breakpoints.borrow();

        breakpoints
            .all_lines()
            .filter_map(|(uri, line)| {
                Some(Breakpoint {
                    filepath: Uri::parse(uri).ok()?.to_game_path(),
                    line_num: i32::try_from(line).unwrap_or(i32::MAX),
                })
            })
            .collect()
    }

    async fn handle(&mut self, context: &Context) -> Exit {
        let mut events = context.events();

        loop {
            let next = {
                let event = pin!(events.receive());
                let command = pin!(self.commands.recv());

                match select(event, command).await {
                    Either::Left((event, _)) => Either::Left(event),
                    Either::Right((command, _)) => Either::Right(command),
                }
            };
            let exit = match next {
                Either::Left(Some(event)) => self.handle_event(context, event).await,
                Either::Left(None) => Some(Exit::Crash {
                    message: "Grey Hack's message hook closed the connection.".to_owned(),
                    stack: Vec::new(),
                }),
                Either::Right(command) => self.handle_command(context, command).await,
            };

            if let Some(exit) = exit {
                return exit;
            }
        }
    }

    async fn handle_event(
        &mut self,
        context: &Context,
        event: GreybelNotification,
    ) -> Option<Exit> {
        match event {
            GreybelNotification::PrintSentClientRpc(print) => {
                if print.replace_text {
                    self.io.stdout.clear();
                }

                self.io
                    .stdout
                    .print(&print.zip_output.decode_text(), PrintOptions::default());
            }
            GreybelNotification::ClearScreenClientRpc(_) => self.io.stdout.clear(),
            GreybelNotification::InputSentClientRpc(input) => {
                let prompt = input.zip_output.decode_text();
                let read = async {
                    if input.any_key {
                        self.io.stdin.read_key(&prompt).await.map(Key::to_game_name)
                    } else {
                        let echo = if input.is_password {
                            Echo::Masked
                        } else {
                            Echo::Visible
                        };

                        self.io.stdin.read_line(&prompt, echo).await
                    }
                };
                let read = pin!(read);
                let termination = pin!(self.commands.wait_for_termination(|| {}));

                match select(read, termination).await {
                    Either::Left((line, _)) => {
                        let _ = context.send_input(&line.unwrap_or_default()).await;
                    }
                    Either::Right(_) => return Some(Exit::Termination),
                }
            }
            GreybelNotification::ContextBreakpointRpc(stop) => self.stop(context, &stop).await,
            GreybelNotification::TerminalImageRpc(image) => {
                let _ = self.store_image(&image);
            }
            GreybelNotification::TerminalFrameRpc(frame) => {
                self.state.game_image.replace(Some(Ok(frame.png.0.clone())));
                self.state.host.report_game_frame(&GameFrame {
                    time_microseconds: u64::try_from(frame.time_microseconds).unwrap_or(0),
                    png: frame.png,
                });
            }
            GreybelNotification::ContextProfileRpc(report) => {
                match report.entries.decode_json::<Vec<ProfileEntry>>() {
                    Some(entries) => {
                        if let Some(profile) = &self.profile {
                            self.state
                                .host
                                .report_profile(&ProfileReport::from(profile.create(entries)));
                            self.report_message(
                                "In-game profile self time excludes Grey Hack's pauses between execution slices; total and wait include them."
                                    .to_owned(),
                            );
                        }
                    }
                    None => self.report_message(
                        "Grey Hack returned an invalid in-game profile.".to_owned(),
                    ),
                }
            }
            GreybelNotification::FinishedContextRpc(outcome) => {
                return Some(if outcome.failed {
                    Exit::Crash {
                        message: "The program failed in Grey Hack.".to_owned(),
                        stack: Vec::new(),
                    }
                } else {
                    Exit::Completion
                });
            }
            GreybelNotification::ContextUnexpectedErrorRpc(error) => {
                return Some(Exit::Crash {
                    message: error.message.into_owned(),
                    stack: Vec::new(),
                });
            }
            GreybelNotification::DisposedContextRpc(_) => return Some(Exit::Termination),
            _ => {}
        }

        None
    }
}
