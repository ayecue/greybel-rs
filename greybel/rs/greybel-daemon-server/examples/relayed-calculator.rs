//! Serves the duplex conformance calculator over stdin/stdout until its channel closes; it listens again after each
//! connection, so the daemon tests transfer it between clients.

use duplex_core::{Channel, ChannelOptions};
use duplex_driver_stdio::StreamDriver;
use duplex_test_support::conformance::Adder;
use duplex_test_support::conformance::calculator::{Calculator, CalculatorRouter as _};
use tokio::task::LocalSet;

fn main() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Tokio's runtime builds");

    LocalSet::new().block_on(&runtime, async {
        let transport = StreamDriver::from_stdio();
        let calculator =
            Channel::<Calculator, _>::new(&transport, ChannelOptions::without_health_checks());

        Adder.attach(&calculator);
        calculator.close_event().await;
    });
}
