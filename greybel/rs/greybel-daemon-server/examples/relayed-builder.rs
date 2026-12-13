use duplex_driver_stream::StreamDriver;
use greybel_builder::Builder;
use tokio::task::LocalSet;

fn main() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Tokio's runtime builds");

    LocalSet::new().block_on(&runtime, async {
        let transport = StreamDriver::from_stdio();

        Builder::new(&transport).serve().await;
    });
}
