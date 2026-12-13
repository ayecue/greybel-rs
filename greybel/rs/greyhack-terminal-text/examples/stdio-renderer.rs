use duplex_driver_stream::StreamDriver;
use greyhack_terminal_text::Renderer;
use tokio::task::LocalSet;

fn main() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Tokio's runtime builds");

    LocalSet::new().block_on(&runtime, async {
        let transport = StreamDriver::from_stdio();

        Renderer::new(&transport).serve().await;
    });
}
