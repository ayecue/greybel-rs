use std::convert::Infallible;
use std::process::ExitCode;

use duplex_driver_process::Worker;
use greyhack_terminal_text::Renderer;

fn main() -> ExitCode {
    Worker::new().serve(|transport| async move {
        Renderer::new(&transport).serve().await;

        Ok::<(), Infallible>(())
    })
}
