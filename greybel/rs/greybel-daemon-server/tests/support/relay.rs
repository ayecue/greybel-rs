use duplex_core::{Peer, Protocol};
use greybel_daemon_server::protocol::client::{ChannelRole, RelayChannel};

/// The relay of `P`'s channel, in which the program has `program_role`.
pub fn relay<P: Peer>(program_role: ChannelRole) -> RelayChannel {
    RelayChannel {
        channel: <P::Protocol as Protocol>::CHANNEL_ID,
        program_role,
    }
}
