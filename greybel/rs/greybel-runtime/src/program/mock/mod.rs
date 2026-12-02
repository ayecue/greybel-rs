mod debugger;
mod entry;
mod inspection;

use std::cell::RefCell;
use std::pin::pin;
use std::rc::Rc;

use futures_util::future::{Either, select};
use greybel_bundler::{AssetBundle, AssetRecord};
use greybel_core::SyntaxFeatures;
use greybel_documents::{AsyncResourceProvider, Uri};
use greybel_interpreter::{
    InterpreterError, InterpreterOptions, Param, Pin, ProfileFlags, RunResult, StopLineIndex,
    Value, Vm,
};
use greybel_io::{Io, TerminalExtension};
use greybel_terminal_extension::TerminalSize;
use greyhack_behaviour::{ROOT_USER, path};
use greyscript_intrinsics::protocol::ClientEnd;
use greyscript_intrinsics::{GreyHackInterpreter, ServerConnection, WorldFileWriter};

use super::binary::{self, BinaryTarget};
use crate::protocol::{
    Exit, Launch, LaunchFailure, LogMessage, ProfileReport, RunUser, SourceLocation, StopReason,
};
use crate::runtime::{CommandQueue, Host, RuntimeState};
use crate::uri::EditorUri as _;
use crate::world::LaunchWorld;

pub const PLAYER_USER: &str = "test";

const WORLD_DISCONNECT: &str =
    "the world server closed the connection: its world was reset or the server stopped";

const EVALUATION_GLOBAL: &str = "__greybel_evaluation";

type MockGame<H> = GreyHackInterpreter<<H as Host>::Provider>;

trait StartedGame {
    fn vm(&mut self) -> &mut Vm;
}

impl<P: AsyncResourceProvider> StartedGame for GreyHackInterpreter<P> {
    fn vm(&mut self) -> &mut Vm {
        self.interpreter_mut().vm_mut().expect("a started program")
    }
}

pub(crate) struct MockProgram<'r, H: Host> {
    state: &'r Rc<RuntimeState<H>>,
    commands: &'r mut CommandQueue,
    evaluation_value: Rc<RefCell<Option<Pin>>>,
    memory_limit: usize,
}

impl<'r, H: Host> MockProgram<'r, H> {
    pub(crate) async fn run(
        state: &'r Rc<RuntimeState<H>>,
        commands: &'r mut CommandQueue,
        launch: &Launch<'static>,
        seed: &str,
        memory_limit: u32,
        user: RunUser,
    ) -> Result<Exit, LaunchFailure> {
        let mut program = Self {
            state,
            commands,
            evaluation_value: Rc::default(),
            memory_limit: usize::try_from(memory_limit)
                .map_or(usize::MAX, |limit| limit.saturating_mul(1 << 20)),
        };
        let LaunchWorld {
            connection: world,
            guard: _guard,
        } = state.host.create_world(seed).await?;
        let user = match user {
            RunUser::User => PLAYER_USER,
            RunUser::Root => ROOT_USER,
        };

        let assets = program.write_assets(launch, &world).await?;

        let mut game = program.start(launch, &world, user).await?;
        let control = &state.control;

        let is_pausable = launch.is_pausable();

        if is_pausable {
            game.vm().set_debug_control(Rc::clone(control));
        }

        if launch.debug
            && let Some(program) = game.interpreter().program()
        {
            state.attach_breakpoints(StopLineIndex::new(program));
        }

        if launch.debug && launch.stop_on_entry {
            state.stop_reason.set(Some(StopReason::Entry));
            control.pause();
        }

        let (exit, end) = {
            let drive = pin!(program.drive(&mut game, is_pausable));

            match select(drive, pin!(world.wait_for_disconnect())).await {
                Either::Left((outcome, _)) => outcome,
                Either::Right(((), _)) => (
                    Exit::Crash {
                        message: WORLD_DISCONNECT.to_owned(),
                        stack: Vec::new(),
                    },
                    ClientEnd::Error,
                ),
            }
        };

        if let Some(assets) = &assets {
            for misplacement in assets.find_misplacements(&game.missing_paths()) {
                state.host.report_log(&LogMessage {
                    text: misplacement.into(),
                    location: None,
                });
            }
        }

        let profile = game.interpreter_mut().take_profile();

        game.end(end).await;

        if let Some(profile) = profile {
            state.host.report_profile(&ProfileReport::from(profile));
        }

        state.detach_breakpoints();
        state.terminal.take();
        state.stop_reason.set(None);
        control.resume();

        Ok(exit)
    }

    /// Writes the project's assets into the world; returns them when the project has any.
    async fn write_assets(
        &self,
        launch: &Launch<'static>,
        world: &ServerConnection,
    ) -> Result<Option<AssetBundle>, LaunchFailure> {
        let Some(assets) = launch
            .collect_assets(&self.state.provider(launch))
            .await?
            .filter(|assets| !assets.files.is_empty())
        else {
            return Ok(None);
        };
        let writer = WorldFileWriter::start(world, ROOT_USER)
            .await
            .map_err(|error| LaunchFailure::create_invalid(error.to_string()))?;
        let result = Self::upload_assets(&writer, &assets).await;

        writer.end().await;

        let upload = result?;

        self.state.host.report_log(&LogMessage {
            text: upload.into(),
            location: None,
        });

        Ok(Some(assets))
    }

    /// Writes the assets the folder's record lists with other content, deletes those the project no longer has, and
    /// writes the new record; returns the summary.
    async fn upload_assets(
        writer: &WorldFileWriter,
        assets: &AssetBundle,
    ) -> Result<String, LaunchFailure> {
        let record_path = assets.record_path();
        let previous = writer
            .read(&record_path)
            .await
            .ok()
            .flatten()
            .and_then(|text| AssetRecord::parse(&text));
        let upload = assets.plan_upload(previous.as_ref());

        if upload.is_record_current {
            return Ok(assets.summarize(&upload));
        }

        for file in &upload.writes {
            let ingame_path = assets.ingame_path(file);

            writer
                .write(&ingame_path, &file.content)
                .await
                .map_err(|error| {
                    LaunchFailure::create_invalid(format!(
                        "The asset {} couldn't be written to {ingame_path}: {error}",
                        file.path
                    ))
                })?;
        }

        for path in &upload.deletions {
            let ingame_path = format!("{}/{path}", assets.ingame_folder);

            writer.delete(&ingame_path).await.map_err(|error| {
                LaunchFailure::create_invalid(format!(
                    "The removed asset {ingame_path} couldn't be deleted: {error}"
                ))
            })?;
        }

        writer
            .write(&record_path, &upload.record.format())
            .await
            .map_err(|error| {
                LaunchFailure::create_invalid(format!(
                    "The asset record {record_path} couldn't be written: {error}"
                ))
            })?;

        Ok(assets.summarize(&upload))
    }

    async fn start(
        &self,
        launch: &Launch<'static>,
        world: &ServerConnection,
        user: &str,
    ) -> Result<MockGame<H>, LaunchFailure> {
        let size = launch
            .terminal_size
            .as_ref()
            .map_or(TerminalSize::DEFAULT, |area| {
                TerminalSize::new(area.width, area.height)
            });
        let terminal = TerminalExtension::new(size);
        let Io { stdout, stdin } = Rc::clone(&terminal).wrap(self.state.host.io());

        self.state.terminal.replace(Some(terminal));

        self.state.host.report_program_start();

        let options = InterpreterOptions {
            target: launch.entry.to_canonical(),
            params: launch.params.iter().map(ToString::to_string).collect(),
            environment: launch
                .variables
                .iter()
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
            debug: launch.debug,
            profile: ProfileFlags::from_bits(launch.profile.unwrap_or(0)),
            strict_mode: launch.strict_mode,
            syntax_features: SyntaxFeatures::without_names(
                launch
                    .disabled_syntax
                    .iter()
                    .flat_map(|names| names.iter())
                    .map(String::as_str),
            ),
            memory_limit: self.memory_limit,
            stdout,
            stdin,
            ..InterpreterOptions::new(self.state.host.clock())
        };
        let program_path = path::join(&path::home(user), &launch.program_name);
        let mut game = GreyHackInterpreter::start_at(
            world,
            user,
            Some(&program_path),
            options,
            self.state.provider(launch),
        )
        .await
        .map_err(|error| LaunchFailure::create_invalid(error.to_string()))?;
        let interpreter = game.interpreter_mut();
        let start_result = match interpreter.compile().await {
            Ok(_) => interpreter.start().await,
            Err(error) => Err(error),
        };

        if let Err(error) = start_result {
            let location = match &error {
                InterpreterError::Documents(error) => {
                    SourceLocation::from_syntax_error(error, &self.state.provider(launch)).await
                }
                _ => None,
            };

            return Err(LaunchFailure::Invalid {
                message: error.to_string(),
                location,
            });
        }

        let provider = self.state.provider(launch);
        let binary = binary::name_sources(
            binary::build(launch, &provider, BinaryTarget::Simulator).await?,
            Uri::slash_label,
        );

        game.install_binary(&binary)
            .await
            .map_err(|error| LaunchFailure::create_invalid(error.to_string()))?;

        let evaluation_value = Rc::clone(&self.evaluation_value);
        let vm = game.vm();
        let capture = vm.add_native([Param::new("value")], move |vm, arguments| {
            let pin = vm.pin(arguments.get("value").clone());

            if let Some(previous) = evaluation_value.borrow_mut().replace(pin) {
                vm.unpin(&previous);
            }

            Ok(Value::Null)
        });
        let api = vm.api();

        api.set(vm.heap_mut(), Value::from(EVALUATION_GLOBAL), capture);

        Ok(game)
    }

    async fn drive(&mut self, game: &mut MockGame<H>, is_pausable: bool) -> (Exit, ClientEnd) {
        let state = self.state;
        let pause = || {
            if is_pausable {
                state.stop_reason.set(Some(StopReason::Pause));
                state.control.pause();
            }
        };

        loop {
            let result = {
                let resume = pin!(self.state.run_with_yields(game.resume()));
                let editor = pin!(self.commands.wait_for_termination(pause));

                match select(editor, resume).await {
                    Either::Left(_) => return (Exit::Termination, ClientEnd::Stopped),
                    Either::Right((result, _)) => result,
                }
            };

            match result {
                Ok(RunResult::Complete) if game.has_ended() => {
                    return (Exit::Termination, ClientEnd::Acknowledged);
                }
                Err(_) if game.has_ended() => return (Exit::Completion, ClientEnd::Acknowledged),
                Ok(RunResult::Complete) => return (Exit::Completion, ClientEnd::Finished),
                Ok(RunResult::Breakpoint(location)) => {
                    if let Some(exit) = self.serve_stop(game, location).await {
                        return (exit, ClientEnd::Stopped);
                    }
                }
                Err(InterpreterError::Runtime(error)) => {
                    let exit = Exit::Crash {
                        message: error.to_string(),
                        stack: error.stack.iter().map(SourceLocation::from).collect(),
                    };

                    return (exit, ClientEnd::Error);
                }
                Err(error) => {
                    let exit = Exit::Crash {
                        message: error.to_string(),
                        stack: Vec::new(),
                    };

                    return (exit, ClientEnd::Error);
                }
            }
        }
    }
}
