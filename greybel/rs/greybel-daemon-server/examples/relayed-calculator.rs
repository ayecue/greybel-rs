use std::convert::Infallible;
use std::process::ExitCode;

use duplex_core::{Channel, ChannelOptions};
use duplex_driver_process::Worker;
use duplex_test_support::fixtures::Adder;
use duplex_test_support::fixtures::calculator_provider::{Calculator, CalculatorRouter as _};

fn main() -> ExitCode {
    Worker::new().serve(|transport| async move {
        let calculator =
            Channel::<Calculator, _>::new(&transport, ChannelOptions::without_health_checks());

        Adder.attach(&calculator);
        calculator.close_event().await;

        Ok::<(), Infallible>(())
    })
}
