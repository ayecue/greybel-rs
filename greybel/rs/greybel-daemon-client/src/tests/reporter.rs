use duplex_driver_memory::MemoryDriver;
use duplex_test_support::Memory;
use duplex_test_support::future::poll_ready_output;

use super::*;

#[test]
fn should_request_a_stop_when_the_daemon_connection_closes() {
    let (host, _remote, queue) = Memory::create_transports();
    let (program, daemon) = MemoryDriver::create_pair(host.driver().scheduler().clone());
    let reporter = TaskReporter::open(&program);
    let daemon_channel = Channel::<<Program as duplex_core::Peer>::Remote, _>::new(
        &daemon,
        ChannelOptions::default(),
    );

    queue.run_tasks();
    drop(daemon_channel);
    drop(daemon);
    queue.run_tasks();

    poll_ready_output(reporter.await_stop_request());
}
