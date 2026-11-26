use duplex_core::{Peer, Protocol};
use greybel_daemon_server::protocol::client::{ChannelRole, RelayChannel};

pub fn create_relay<P: Peer>(program_role: ChannelRole) -> RelayChannel {
    RelayChannel {
        channel: <P::Protocol as Protocol>::CHANNEL_ID,
        program_role,
    }
}
