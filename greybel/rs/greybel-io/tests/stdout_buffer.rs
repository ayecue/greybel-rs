use std::time::Duration;

use greybel_io::{Output, Stdout, *};
use greybel_test_support::editor::io::create_line;

use crate::support::stdout_buffer::{batches, create_stdout, print, read_work_times};

#[test]
fn should_report_work_time_without_waits_since_the_previous_batch() {
    let (stdout, time) = create_stdout();

    time.advance(Duration::from_millis(3));
    print(&stdout, "first");
    time.advance(Duration::from_millis(7));
    stdout.start_wait();
    stdout.flush();
    time.advance(Duration::from_millis(250));
    stdout.finish_wait();
    time.advance(Duration::from_millis(11));
    print(&stdout, "second");
    stdout.start_wait();
    stdout.flush();
    time.advance(Duration::from_millis(250));

    assert_eq!(
        read_work_times(&stdout),
        [
            Some(Duration::from_millis(3)),
            Some(Duration::from_millis(18)),
        ]
    );
}

#[test]
fn should_report_only_external_work_after_source_change() {
    let (stdout, time) = create_stdout();

    stdout.use_external_work();
    time.advance(Duration::from_millis(40));
    print(&stdout, "first");
    stdout.flush();
    stdout.report_work(Duration::from_millis(2));
    stdout.report_work(Duration::from_millis(3));
    time.advance(Duration::from_millis(250));
    print(&stdout, "second");
    stdout.flush();
    time.advance(Duration::from_millis(250));
    print(&stdout, "third");
    stdout.flush();

    assert_eq!(
        read_work_times(&stdout),
        [None, Some(Duration::from_millis(5)), None]
    );
}

#[test]
fn should_show_only_the_first_print_before_the_interval() {
    let (stdout, _time) = create_stdout();

    print(&stdout, "a");
    print(&stdout, "b");
    print(&stdout, "c");
    stdout.flush_if_due();
    assert_eq!(batches(&stdout), [vec![create_line("a")]]);
}

#[test]
fn should_show_the_waiting_prints_once_the_interval_passed() {
    let (stdout, time) = create_stdout();

    print(&stdout, "a");
    print(&stdout, "b");
    print(&stdout, "c");
    stdout.flush_if_due();
    time.advance(DEFAULT_INTERVAL);
    print(&stdout, "d");
    assert_eq!(
        batches(&stdout),
        [
            vec![create_line("a")],
            vec![create_line("b"), create_line("c"), create_line("d")]
        ]
    );
}

#[test]
fn should_show_the_queue_on_a_yield_once_the_interval_passed() {
    let (stdout, time) = create_stdout();

    print(&stdout, "a");
    print(&stdout, "b");
    time.advance(DEFAULT_INTERVAL);
    stdout.flush_if_due();
    assert_eq!(
        batches(&stdout),
        [vec![create_line("a")], vec![create_line("b")]]
    );
}

#[test]
fn should_queue_prints_while_the_queue_is_under_its_capacity() {
    let (stdout, _) = create_stdout();
    let stdout = stdout.with_capacity(2);

    print(&stdout, "a");
    print(&stdout, "b");
    assert_eq!(batches(&stdout).len(), 1);
}

#[test]
fn should_show_a_full_queue_without_waiting() {
    let (stdout, _) = create_stdout();
    let stdout = stdout.with_capacity(2);

    print(&stdout, "a");
    print(&stdout, "b");
    print(&stdout, "c");
    assert_eq!(
        batches(&stdout),
        [
            vec![create_line("a")],
            vec![create_line("b"), create_line("c")]
        ]
    );
}

#[test]
fn should_keep_the_output_before_a_clear_in_its_batch() {
    let (stdout, _) = create_stdout();

    print(&stdout, "shown");
    print(&stdout, "wiped");
    stdout.clear();
    print(&stdout, "after");
    stdout.flush();
    assert_eq!(
        batches(&stdout),
        [
            vec![create_line("shown")],
            vec![create_line("wiped"), Output::Clear, create_line("after")]
        ]
    );
}

#[test]
fn should_flush_pre_clear_output_after_interval() {
    let (stdout, time) = create_stdout();

    print(&stdout, "start");
    stdout.clear();
    print(&stdout, "frame 1");
    time.advance(DEFAULT_INTERVAL);
    stdout.clear();
    print(&stdout, "frame 2");
    stdout.flush();
    assert_eq!(
        batches(&stdout),
        [
            vec![create_line("start")],
            vec![Output::Clear, create_line("frame 1")],
            vec![Output::Clear, create_line("frame 2")]
        ]
    );
}

#[test]
fn should_show_every_print_with_a_zero_interval() {
    let (stdout, _) = create_stdout();
    let stdout = stdout.with_interval(Duration::ZERO);

    print(&stdout, "a");
    print(&stdout, "b");
    assert_eq!(
        batches(&stdout),
        [vec![create_line("a")], vec![create_line("b")]]
    );
}

#[test]
fn should_show_nothing_on_a_flush_with_nothing_queued() {
    let (stdout, _) = create_stdout();

    stdout.flush();
    assert!(batches(&stdout).is_empty());
}

#[test]
fn should_show_nothing_on_a_due_flush_with_nothing_queued() {
    let (stdout, _) = create_stdout();

    stdout.flush();
    stdout.flush_if_due();
    assert!(batches(&stdout).is_empty());
}
