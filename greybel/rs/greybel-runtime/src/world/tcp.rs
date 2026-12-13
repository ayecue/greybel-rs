use duplex_core::{Channel, ChannelOptions};
use duplex_driver_stream::StreamDriver;
use greyscript_intrinsics::ServerConnection;
use greyscript_intrinsics::protocol::Program;
use tokio::net::TcpStream;

pub async fn connect_over_tcp(address: &str) -> std::io::Result<ServerConnection> {
    let transport = StreamDriver::from_tcp(TcpStream::connect(address).await?)?;

    Ok(ServerConnection::new(
        Channel::<Program, StreamDriver>::new(&transport, ChannelOptions::default()),
    ))
}
