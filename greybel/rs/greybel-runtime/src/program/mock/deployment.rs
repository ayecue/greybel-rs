use std::cell::RefCell;
use std::io;
use std::rc::Rc;

use greybel_deploy::{DeployReport, DeploySession};
use greybel_interpreter::{Clock, InterpreterOptions, RunResult};
use greybel_io::{Echo, InputFuture, Key, PrintOptions, Stdin, Stdout};
use greyscript_intrinsics::protocol::ClientEnd;
use greyscript_intrinsics::{GreyHackInterpreter, ServerConnection, SingleSourceProvider};

/// Runs Greybel's deploy script against the simulated world, with the commands it receives in Grey Hack.
pub(crate) struct WorldDeployment<'a> {
    pub(crate) world: &'a ServerConnection,
    pub(crate) user: &'a str,
    pub(crate) clock: Rc<dyn Clock>,
}

/// The script's input: the session's response to each prompt.
struct SessionInput(Rc<RefCell<DeploySession>>);

/// The script's progress lines, which the simulator doesn't show.
struct SilentOutput;

impl Stdin for SessionInput {
    fn read_line(&self, prompt: &str, _echo: Echo) -> InputFuture<String> {
        let input = self.0.borrow_mut().respond(prompt);

        Box::pin(async move { input.map_err(|error| io::Error::other(error.to_string())) })
    }

    fn read_key(&self, _prompt: &str) -> InputFuture<Key> {
        Box::pin(async {
            Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "the deploy script reads lines only",
            ))
        })
    }
}

impl Stdout for SilentOutput {
    fn print(&self, _text: &str, _options: PrintOptions) {}

    fn clear(&self) {}
}

impl WorldDeployment<'_> {
    const TARGET: &str = "greybel-deploy.src";

    pub(crate) async fn run(&self, session: DeploySession) -> Result<DeployReport, String> {
        let script = session.script();
        let session = Rc::new(RefCell::new(session));
        let options = InterpreterOptions {
            target: Self::TARGET.to_owned(),
            stdout: Rc::new(SilentOutput),
            stdin: Rc::new(SessionInput(Rc::clone(&session))),
            ..InterpreterOptions::new(Rc::clone(&self.clock))
        };
        let mut game = GreyHackInterpreter::start(
            self.world,
            self.user,
            options,
            SingleSourceProvider::new(Self::TARGET, script),
        )
        .await
        .map_err(|error| error.to_string())?;
        let interpreter = game.interpreter_mut();
        let mut result = match interpreter.compile().await {
            Ok(_) => interpreter.start().await.map(|()| RunResult::Complete),
            Err(error) => Err(error),
        };

        while matches!(result, Ok(RunResult::Complete)) && !game.has_ended() {
            result = game.resume().await;

            if matches!(result, Ok(RunResult::Complete)) {
                break;
            }
        }

        game.end(if result.is_ok() {
            ClientEnd::Finished
        } else {
            ClientEnd::Error
        })
        .await;
        drop(game);
        result.map_err(|error| format!("The deploy script failed: {error}"))?;

        Rc::try_unwrap(session)
            .map_err(|_| "the deploy script still runs".to_owned())?
            .into_inner()
            .into_report()
            .map_err(|error| error.to_string())
    }
}
