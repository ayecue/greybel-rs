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

#[test]
fn should_refuse_a_retain_once_the_service_stops() {
    let (host, _remote, queue) = Memory::create_transports();
    let (program, daemon) = MemoryDriver::create_pair(host.driver().scheduler().clone());
    let reporter = TaskReporter::open(&program);
    let daemon_channel = Channel::<<Program as duplex_core::Peer>::Remote, _>::new(
        &daemon,
        ChannelOptions::default(),
    );

    queue.run_tasks();

    let first_retain = daemon_channel.send(&Retain {}).expect("sends the retain");

    queue.run_tasks();

    let is_retained = reporter.is_retained();
    let can_stop_with_retention = reporter.stop_unless_active();

    daemon_channel.send(&Release {}).expect("sends the release");
    queue.run_tasks();

    let can_stop = reporter.stop_unless_active();
    let second_retain = daemon_channel.send(&Retain {}).expect("sends the retain");

    queue.run_tasks();

    assert_eq!(
        (
            poll_ready_output(first_retain).ok(),
            is_retained,
            can_stop_with_retention,
            can_stop,
            poll_ready_output(second_retain).ok()
        ),
        (Some(true), true, false, true, Some(false))
    );
}
