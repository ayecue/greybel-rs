use std::convert::Infallible;
use std::process::ExitCode;

use duplex_driver_process::Worker;
use greybel_builder::Builder;

fn main() -> ExitCode {
    Worker::new().serve(|transport| async move {
        Builder::new(&transport).serve().await;

        Ok::<(), Infallible>(())
    })
}
