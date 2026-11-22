use typedef_schema::{Field, Name};

use crate::model::{Message, Peer, Protocol};

const PEERS_SUFFIX: &str = "Peer";
const HANDSHAKE_SUFFIX: &str = "Handshake";
const ROUTER_SUFFIX: &str = "Router";
const CHANNEL_SUFFIX: &str = "Channel";
const NOTIFICATION_SUFFIX: &str = "Notification";
const HANDLER_PREFIX: &str = "on";
const SEND_PREFIX: &str = "send";
const MIGRATION_SUFFIX: &str = "Migration";
const MIGRATE_PREFIX: &str = "migrate";

/// Value or structural segment in a message exchange.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MessageSegment {
    /// Initial message body, which also starts the sender message stream when present.
    Message,
    /// Sender message-stream item.
    MessageItem,
    /// Sender message-stream end value.
    MessageEnd,
    /// Streamed response start value.
    ResponseStart,
    /// Streamed response item.
    ResponseItem,
    /// Successful response end value.
    ResponseEnd,
    /// Declared failure value.
    Failure,
}

impl MessageSegment {
    /// Returns every message segment in exchange order.
    pub const ALL: [Self; 7] = [
        Self::Message,
        Self::MessageItem,
        Self::MessageEnd,
        Self::ResponseStart,
        Self::ResponseItem,
        Self::ResponseEnd,
        Self::Failure,
    ];

    #[must_use]
    pub fn to_pascal(self) -> &'static str {
        match self {
            Self::Message => "Message",
            Self::MessageItem => "MessageItem",
            Self::MessageEnd => "MessageEnd",
            Self::ResponseStart => "ResponseStart",
            Self::ResponseItem => "ResponseItem",
            Self::ResponseEnd => "ResponseEnd",
            Self::Failure => "Failure",
        }
    }

    #[must_use]
    pub fn is_response(self) -> bool {
        matches!(
            self,
            Self::ResponseStart | Self::ResponseItem | Self::ResponseEnd | Self::Failure
        )
    }
}

/// Definition element used for generated naming.
#[derive(Debug, Clone, Copy)]
pub enum Symbol<'d> {
    /// Declared protocol, peer, message, type, variant, or member.
    Declared(&'d str),
    /// Declaration containing both protocol peers.
    Peers(&'d Protocol),
    /// Protocol handshake declaration.
    Handshake(&'d Protocol),
    /// Peer router declaration.
    Router(&'d Peer),
    /// Peer channel declaration.
    Channel(&'d Peer),
    /// Enum of notifications handled by a peer.
    Notification(&'d Peer),
    /// Message handler method.
    Handler(&'d Message),
    /// Message-sending channel method.
    Send(&'d Message),
    /// Field declared in `snake_case`.
    Field(&'d Field),
    /// Major-version protocol migration type.
    Migration(&'d Protocol, u16),
    /// Message-segment migration method.
    Migrate(&'d Message, MessageSegment),
}

impl Symbol<'_> {
    #[must_use]
    pub fn name(self) -> Name {
        match self {
            Self::Declared(name) => Name::of_pascal(name),
            Self::Peers(protocol) => Name::of_pascal(&protocol.name).with_suffix(PEERS_SUFFIX),
            Self::Handshake(protocol) => {
                Name::of_pascal(&protocol.name).with_suffix(HANDSHAKE_SUFFIX)
            }
            Self::Router(peer) => Name::of_pascal(&peer.name).with_suffix(ROUTER_SUFFIX),
            Self::Channel(peer) => Name::of_pascal(&peer.name).with_suffix(CHANNEL_SUFFIX),
            Self::Notification(peer) => {
                Name::of_pascal(&peer.name).with_suffix(NOTIFICATION_SUFFIX)
            }
            Self::Handler(message) => Name::of_pascal(&message.name).with_prefix(HANDLER_PREFIX),
            Self::Send(message) => Name::of_pascal(&message.name).with_prefix(SEND_PREFIX),
            Self::Field(field) => Name::of_snake(&field.name),
            Self::Migration(protocol, major) => Name::of_pascal(&protocol.name)
                .with_suffix(MIGRATION_SUFFIX)
                .with_suffix(&major.to_string()),
            Self::Migrate(message, MessageSegment::Message) => {
                Name::of_pascal(&message.name).with_prefix(MIGRATE_PREFIX)
            }
            Self::Migrate(message, segment) => Name::of_pascal(&message.name)
                .with_prefix(MIGRATE_PREFIX)
                .extend_pascal(segment.to_pascal()),
        }
    }

    #[must_use]
    pub fn to_pascal(self) -> String {
        self.name().to_pascal()
    }
}
