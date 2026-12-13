use duplex_core::{Channel, ChannelOptions};
use duplex_driver_stream::StreamDriver;
use duplex_test_support::fixtures::Adder;
use duplex_test_support::fixtures::calculator_provider::{Calculator, CalculatorRouter as _};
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
