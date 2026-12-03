use duplex_core::{Channel, Message, OutboundMessage, Peer};
use duplex_driver_stdio::StreamDriver;
use typecast_binary::Binary;

pub mod bridge {
    duplex_core::include_protocol!("$PROTOCOLS/browser", major = 1, role = client);
}

pub mod renderer {
    duplex_core::include_protocol!("$PROTOCOLS/browser", major = 1, role = provider);
}

type ChannelSend<P> = dyn FnOnce(&Channel<P, StreamDriver>) -> bool + Send;

/// A message of peer `P`, queued for the thread that owns the channel.
pub struct Delivery<P: Peer>(Box<ChannelSend<P>>);

impl<P: Peer> Delivery<P> {
    pub fn new<M>(message: M) -> Self
    where
        M: OutboundMessage<Binary> + Message<Sender = P> + Send + 'static,
    {
        Self(Box::new(move |channel| channel.send(&message).is_ok()))
    }

    /// False if the channel is closed.
    pub fn send(self, channel: &Channel<P, StreamDriver>) -> bool {
        (self.0)(channel)
    }
}
