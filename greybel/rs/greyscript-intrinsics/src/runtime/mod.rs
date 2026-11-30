mod child;
mod connection;
mod file_writer;
mod handle;
mod interpreter;
mod programs;

pub use child::ChildRunner;
pub use connection::ServerConnection;
pub use file_writer::WorldFileWriter;
use greybel_documents::AsyncResourceProvider;
use greybel_interpreter::{Interpreter, Scheduler};
pub(crate) use handle::Handle;
pub use interpreter::{GreyHackError, GreyHackInterpreter, ProgramBinary};

use crate::{GAME_API, Game};

fn register_game<P, S>(
    interpreter: Interpreter<P, S>,
    runner: ChildRunner,
    game: Game,
) -> Interpreter<P, S>
where
    P: AsyncResourceProvider,
    S: Scheduler,
{
    let interpreter = interpreter.with_api(GAME_API).with_host_data(game);

    interpreter.with_host_data(runner)
}
