use duplex_core::{Channel, ChannelOptions};
use duplex_test_support::conformance::create_credentials;
use duplex_test_support::conformance::login::{Member, Service};
use duplex_test_support::{Memory, MemoryQueue};

pub fn create_signing_pair() -> (
    Channel<Member, Memory>,
    Channel<Service, Memory>,
    MemoryQueue,
) {
    Memory::open_pair::<Member>(ChannelOptions::default(), &create_credentials())
}
