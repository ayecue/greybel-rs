use std::time::Duration;

use greyhack_terminal_video::FrameSelection;

use crate::support::create_log;

#[test]
fn should_spread_a_frame_count_over_the_log() {
    let log = create_log(&[0, 100, 200, 300, 400, 500, 600]);
    let frames = log.list_from(1);

    let numbers: Vec<usize> = FrameSelection::Count(3)
        .select(&frames)
        .iter()
        .map(|(number, _)| *number)
        .collect();

    assert_eq!(numbers, [1, 4, 7]);
}

#[test]
fn should_select_the_latest_frame_of_each_interval() {
    let log = create_log(&[0, 260, 520, 780, 1040, 1300]);
    let frames = log.list_from(2);

    let numbers: Vec<usize> = FrameSelection::Interval(Duration::from_millis(500))
        .select(&frames)
        .iter()
        .map(|(number, _)| *number)
        .collect();

    assert_eq!(numbers, [2, 3, 5, 6]);
}

#[test]
fn should_report_frame_intervals_and_output() {
    let log = create_log(&[0, 250, 500, 900]);

    let statistics = log.format_statistics();

    assert_eq!(
        statistics,
        "Frames: 4 in 0.90 s; interval median 0.250 s, max 0.400 s before frame 4 at 0.90 s.\nOutput per frame: \
         median 12 characters, max 12; Grey Hack keeps 160000 per batch."
    );
}
