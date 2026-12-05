mod debugger;
mod files;
mod inspection;
mod keys;
mod profile;

use std::cell::RefCell;
use std::pin::pin;
use std::rc::Rc;
use std::time::Duration;

use files::{GameFile, GameSourceTable};
use futures_util::future::{Either, select};
use greybel_bundler::{PackBundle, PackOverlay};
use greybel_deploy::{DeployPlan, DeploySession};
use greybel_documents::Uri;
use greybel_interpreter::ProfileFlags;
use greybel_io::{Echo, Io, Key, PrintOptions};
use greyhack_message_hook_client::protocol::greyhack::{
    ContextProfileRpc, TerminalFrameRpc, TerminalImageRpc, TerminalLayoutRpc,
};
use greyhack_message_hook_client::protocol::{PLUGIN_VERSION, PROFILE_CAPABILITY_VERSION};
use greyhack_message_hook_client::{
    Breakpoint, CaptureOptions, Client, ClientError, ClientOptions, Context, ContextOptions,
    GreybelNotification, LineProfileEntry, Payload, ProfileEntry,
};
use inspection::GameInspection;
use keys::{GameKey as _, PollKeyRelay};
use profile::GameProfile;
use typedef_core::Bytes;

use super::binary::{self, BinaryTarget};
use crate::protocol::{
    Exit, GameCaptureFailure, GameFrame, GameImage, GameLayout, HookVersionNotice, Launch,
    LaunchFailure, LogMessage, ProfileReport, SourceLocation, StopReason,
};
use crate::runtime::{CommandQueue, Host, RuntimeState};
use crate::uri::EditorUri as _;

pub(crate) struct GameProgram<'r, H: Host> {
    state: &'r Rc<RuntimeState<H>>,
    commands: &'r mut CommandQueue,
    launch: &'r Launch<'static>,
    provider: PackOverlay<H::Provider>,
    io: Io,
    inspection: Option<GameInspection>,
    has_function_profile: bool,
    profile: Option<GameProfile>,
    sources: GameSourceTable,
    error: Option<(String, SourceLocation)>,
}

impl<'r, H: Host> GameProgram<'r, H> {
    const DEPLOY_EVENT_TIMEOUT: Duration = Duration::from_secs(120);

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
            provider: PackOverlay::new(state.provider(launch), &PackBundle::default()),
            io: state.host.io(),
            inspection: None,
            has_function_profile: false,
            profile: None,
            sources: GameSourceTable::default(),
            error: None,
        };

        program.io.stdout.use_external_work();

        let outcome = program.start(&client, program_name).await;

        if launch.debug {
            // Report counts before the launch response.
            state.report_breakpoints();
        }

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

        if !status.has_player_client {
            return Err(LaunchFailure::create_unreachable(
                "Grey Hack has no active game; start a single-player game to run programs in it.",
            ));
        }

        if !status.is_single_player {
            return Err(LaunchFailure::create_invalid(
                "Running programs in Grey Hack needs a single-player game: in multiplayer the programs run on a \
                 server the player doesn't control, so Greybel can't start or debug them there. Building and \
                 importing work in multiplayer; run the program in the simulator or start a single-player game.",
            ));
        }

        self.prepare_profile(client).await;
        self.prepare_capture(client).await;

        self.write_assets(client).await?;

        let options = self.create_context_options(program_name).await?;
        let context = client.create_context(options).await.map_err(|error| {
            LaunchFailure::create_unreachable(format!(
                "Grey Hack didn't start the program: {error}"
            ))
        })?;

        self.state.host.report_program_start();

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
        if !ProfileFlags::from_bits(self.launch.profile.unwrap_or(0))
            .contains(ProfileFlags::FUNCTIONS)
        {
            return;
        }

        self.has_function_profile = match client.profile_capability().await {
            Ok(capability) => capability.version >= PROFILE_CAPABILITY_VERSION,
            Err(_) => false,
        };

        if !self.has_function_profile {
            self.report_message(format!(
                "In-game profiling needs message hook profile support version {PROFILE_CAPABILITY_VERSION}; update it. The program will run without a profile."
            ));
        }
    }

    fn report_message(&self, text: String) {
        self.state.host.report_log(&LogMessage {
            text: text.into(),
            location: None,
            pack_module: None,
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
        self.store_result(Err(message));
    }

    fn store_image(&self, image: &TerminalImageRpc<'_>) -> Result<Vec<u8>, String> {
        let result = if image.error_message.is_empty() {
            Ok(image.png.0.clone())
        } else {
            Err(image.error_message.to_string())
        };

        self.store_result(result.clone());

        result
    }

    fn store_result(&self, result: Result<Vec<u8>, String>) {
        let mut image = self.state.game_image.borrow_mut();

        if result.is_err() && matches!(*image, Some(Ok(_))) {
            // A late capture error does not replace the final image.
            return;
        }

        *image = Some(result);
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

    async fn write_assets(&mut self, client: &Client) -> Result<(), LaunchFailure> {
        let collection = self.launch.collect_assets(&self.provider).await?;

        collection.add_modules(&mut self.provider);

        for message in collection.create_difference_messages() {
            self.state.host.report_log(&message);
        }

        let Some(assets) = collection.bundle else {
            return Ok(());
        };

        if assets.files.is_empty() {
            return Ok(());
        }

        let session = RefCell::new(DeploySession::new(DeployPlan {
            assets: Some(assets.clone()),
            ..DeployPlan::default()
        }));
        let unreachable = |error: ClientError| {
            LaunchFailure::create_unreachable(format!(
                "Grey Hack didn't receive the assets: {error}"
            ))
        };
        let script = session.borrow().script();
        let title = self
            .launch
            .root
            .as_deref()
            .unwrap_or(&self.launch.entry)
            .to_canonical();
        let title = Uri::parse(&title)
            .ok()
            .map(|uri| uri.basename().to_owned())
            .filter(|title| !title.is_empty());
        let deployment = client
            .start_deployment(&script, title.as_deref())
            .await
            .map_err(unreachable)?;
        let end = deployment
            .run(
                Self::DEPLOY_EVENT_TIMEOUT,
                |prompt| session.borrow_mut().respond(prompt),
                |_| {},
            )
            .await
            .map_err(unreachable)?
            .map_err(|error| error.to_string())
            .and_then(|end| {
                if end.error_message.is_empty() {
                    Ok(())
                } else {
                    Err(end.error_message)
                }
            });
        let report = end.and_then(|()| {
            session
                .into_inner()
                .into_report()
                .map_err(|error| error.to_string())
        });
        let report = report.map_err(|error| {
            LaunchFailure::create_invalid(format!(
                "Grey Hack couldn't write the assets to {}: {error}",
                assets.ingame_folder
            ))
        })?;
        let summary = report.summarize_assets(&assets);

        self.report_message(summary);

        Ok(())
    }

    async fn create_context_options(
        &mut self,
        program_name: &str,
    ) -> Result<ContextOptions, LaunchFailure> {
        let launch = self.launch;
        let entry = Uri::parse(&launch.entry.to_canonical())
            .map_err(|error| LaunchFailure::create_invalid(error.to_string()))?;
        let binary = binary::build(launch, &self.provider, BinaryTarget::Game).await?;

        self.sources = GameSourceTable::new(&binary.source_map);

        if self.has_function_profile {
            self.profile = Some(
                GameProfile::new(
                    binary.source_map.clone(),
                    self.sources.clone(),
                    &self.provider,
                    launch,
                )
                .await,
            );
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
            is_profile_enabled: self.has_function_profile,
            is_line_profile_enabled: ProfileFlags::from_bits(launch.profile.unwrap_or(0))
                .contains(ProfileFlags::LINES),
            capture: launch
                .game_capture
                .as_ref()
                .filter(|_| self.capture_error().is_none())
                .map(|capture| CaptureOptions {
                    width: capture.width,
                    height: capture.height,
                    is_frame_enabled: capture.frames,
                }),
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
        let mut keys = PollKeyRelay::new();
        let clock = self.state.host.clock();

        loop {
            let next = {
                let event = pin!(events.receive());
                let command = pin!(self.commands.recv());
                let tick = pin!(clock.sleep(PollKeyRelay::INTERVAL));

                match select(select(event, command), tick).await {
                    Either::Left((Either::Left((event, _)), _)) => Either::Left(event),
                    Either::Left((Either::Right((command, _)), _)) => Either::Right(command),
                    Either::Right(_) => {
                        keys.relay(&self.io.stdin, context).await;

                        continue;
                    }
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

    fn report_frame(&self, frame: TerminalFrameRpc<'_>) {
        self.state.game_image.replace(Some(Ok(frame.png.0.clone())));
        self.state.host.report_game_frame(&GameFrame {
            time_microseconds: u64::try_from(frame.time_microseconds).unwrap_or(0),
            png: frame.png,
            print_count: frame
                .print_count
                .and_then(|count| u32::try_from(count).ok()),
        });
    }

    fn report_layout(&self, layout: &TerminalLayoutRpc<'_>) {
        self.state.host.report_game_layout(&GameLayout {
            time_microseconds: u64::try_from(layout.time_microseconds).unwrap_or(0),
            layout_microseconds: u64::try_from(layout.layout_microseconds).unwrap_or(0),
            character_count: u32::try_from(layout.character_count).unwrap_or(0),
            extension_microseconds: layout
                .extension_microseconds
                .and_then(|time| u64::try_from(time).ok()),
            command_character_count: layout
                .command_character_count
                .and_then(|count| u32::try_from(count).ok()),
            show_count: layout
                .show_count
                .and_then(|count| u32::try_from(count).ok()),
        });
    }

    fn report_profile(&self, report: &ContextProfileRpc<'_>) {
        let lines = report
            .lines
            .as_ref()
            .and_then(|lines| lines.decode_json::<Vec<LineProfileEntry>>())
            .unwrap_or_default();

        match report.entries.decode_json::<Vec<ProfileEntry>>() {
            Some(entries) => {
                if let Some(profile) = &self.profile {
                    self.state
                        .host
                        .report_profile(&ProfileReport::from(profile.create(entries, lines)));
                    self.report_message(
                        "In-game profile self time excludes Grey Hack's pauses between execution slices; total and wait include them."
                            .to_owned(),
                    );
                }
            }
            None => {
                self.report_message("Grey Hack returned an invalid in-game profile.".to_owned())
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
                let termination = pin!(self.commands.await_termination(|| {}));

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
            GreybelNotification::TerminalFrameRpc(frame) => self.report_frame(frame),
            GreybelNotification::TerminalLayoutRpc(layout) => self.report_layout(&layout),
            GreybelNotification::ContextWorkRpc(work) => self.io.stdout.report_work(
                Duration::from_micros(u64::try_from(work.work_microseconds).unwrap_or(0)),
            ),
            GreybelNotification::ContextProfileRpc(report) => self.report_profile(&report),
            GreybelNotification::ContextErrorRpc(error) => {
                self.error = Some((
                    error.message.into_owned(),
                    self.sources.locate(&error.filepath, error.line_num),
                ));
            }
            GreybelNotification::ContextCompletionRpc(outcome) => {
                return Some(if outcome.is_failed {
                    match self.error.take() {
                        Some((message, location)) => Exit::Crash {
                            message,
                            stack: if location.line == 0 {
                                Vec::new()
                            } else {
                                vec![location]
                            },
                        },
                        None => Exit::Crash {
                            message: "The program failed in Grey Hack.".to_owned(),
                            stack: Vec::new(),
                        },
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
            GreybelNotification::ContextDisposalRpc(_) => return Some(Exit::Termination),
            _ => {}
        }

        None
    }
}
