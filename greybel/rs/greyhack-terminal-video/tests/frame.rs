use std::time::Duration;

use greyhack_terminal_video::{Frame, FrameLog, FrameSelection, FrameWindow};

use crate::support::{create_frame, create_log};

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
fn should_select_the_frame_on_screen_at_each_requested_time() {
    let log = create_log(&[0, 260, 520, 780, 1040]);
    let frames = log.list_from(1);

    let numbers: Vec<usize> = FrameSelection::Times(vec![
        Duration::from_millis(100),
        Duration::from_millis(260),
        Duration::from_millis(500),
        Duration::from_millis(800),
        Duration::from_secs(2),
    ])
    .select(&frames)
    .iter()
    .map(|(number, _)| *number)
    .collect();

    assert_eq!(numbers, [1, 2, 4, 5]);
}

#[test]
fn should_describe_requested_times_that_share_a_frame() {
    let log = create_log(&[100, 260, 520]);
    let frames = log.list_from(1);

    let notes = FrameSelection::Times(vec![
        Duration::from_millis(50),
        Duration::from_millis(300),
        Duration::from_millis(400),
        Duration::from_millis(600),
    ])
    .describe_time_matches(&frames);

    assert_eq!(
        notes,
        [
            "0.05 s is before the first frame, at 0.10 s.",
            "0.30 s, 0.40 s show the same frame #2."
        ]
    );
}

#[test]
fn should_select_only_frames_recorded_in_the_window() {
    let log = create_log(&[0, 100, 200, 300, 400, 500, 600]);
    let window = FrameWindow {
        from: Some(Duration::from_millis(200)),
        to: Some(Duration::from_millis(400)),
    };
    let frames = window.filter(&log.list_from(1));

    let numbers: Vec<usize> = FrameSelection::Count(24)
        .select(&frames)
        .iter()
        .map(|(number, _)| *number)
        .collect();

    assert_eq!(numbers, [3, 4, 5]);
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

#[test]
fn should_warn_when_a_replacement_frame_has_several_prints() {
    let mut log = FrameLog::default();

    log.record(Frame {
        prints: 18,
        has_replace: true,
        ..create_frame(0, "frame")
    });
    log.record(create_frame(200, "next frame"));

    let statistics = log.format_statistics();

    assert!(
        statistics.contains(
            "Frame drawing: 18 prints after a replace per frame. Grey Hack sends output every 200 ms and may show \
             the frame half drawn between these prints; join the rows into one string and print it once."
        ),
        "{statistics}"
    );
}

#[test]
fn should_not_warn_about_diagnostics_after_the_final_frame() {
    let mut log = FrameLog::default();

    log.record(Frame {
        prints: 2,
        has_replace: true,
        ..create_frame(0, "frame and diagnostic")
    });

    let statistics = log.format_statistics();

    assert!(!statistics.contains("Frame drawing:"), "{statistics}");
}
