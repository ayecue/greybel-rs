use std::time::Duration;

use greyhack_terminal_video::{Frame, FrameLog, FrameSelection, FrameWindow};

use crate::support::comparison::create_image;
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
         median 12 characters, max 12; Grey Hack retains 160000 per batch.\nPrinted lines over all frames: at most \
         12 visible characters (of 256, frame 2 line 1) and 0 tag characters (of 2048, frame 1 line 1); Grey Hack splits a line \
         past either limit."
    );
}

#[test]
fn should_call_in_game_frames_terminal_updates() {
    let log = create_log(&[0, 250, 500, 900]);

    let statistics = log.format_terminal_update_statistics();

    assert!(
        statistics.starts_with(
            "Terminal updates: 4 in 0.90 s; interval median 0.250 s, max 0.400 s before terminal update 4 at 0.90 s.\nOutput per terminal update:"
        ),
        "{statistics}"
    );
}

#[test]
fn should_report_the_widest_and_most_tagged_printed_lines_of_all_frames() {
    let mut log = FrameLog::default();

    log.record(create_frame(0, "<b>short</b>\nwide wide wide"));
    log.record(create_frame(200, "<color=#ff0000>x</color>"));

    let statistics = log.format_statistics();

    assert!(
        statistics.contains(
            "at most 14 visible characters (of 256, frame 1 line 2) and 23 tag characters (of 2048, frame 2 line 1)"
        ),
        "{statistics}"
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
fn should_note_frames_drawn_faster_than_the_terminal_updates() {
    let mut log = FrameLog::default();
    let mut interval_log = FrameLog::default();

    for time in [200, 400, 600, 800, 1000] {
        log.record(Frame {
            show_count: 100,
            ..create_frame(time, "")
        });
        interval_log.record(Frame {
            show_count: 2,
            replace_count: 1,
            ..create_frame(time, "")
        });
    }

    let statistics = log.format_statistics();

    assert!(
        statistics.contains(
            "\nThe program drew 500 scene frames (`Show` commands) in 1.00 s, but the terminal updated 5 times (5.0 \
             a second), so most frames are never seen; wait for the next tic before drawing the next frame."
        ),
        "{statistics}"
    );
    assert!(
        !interval_log.format_statistics().contains("never seen"),
        "{}",
        interval_log.format_statistics()
    );
}

#[test]
fn should_note_replacing_prints_instead_of_half_drawn_frames() {
    let mut log = FrameLog::default();

    for time in [200, 400, 600] {
        log.record(Frame {
            prints: 50,
            has_replace: true,
            replace_count: 50,
            ..create_frame(time, "")
        });
    }

    let statistics = log.format_statistics();

    assert!(
        statistics.contains("The program drew 150 replacing prints in 0.60 s"),
        "{statistics}"
    );
    assert!(!statistics.contains("Frame drawing:"), "{statistics}");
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

#[test]
fn should_name_frames_that_the_log_no_longer_keeps() {
    let times: Vec<u64> = (0..=FrameLog::FRAME_LIMIT as u64)
        .map(|index| 1000 + index * 10)
        .collect();
    let log = create_log(&times);
    let selection = FrameSelection::Times(vec![
        Duration::from_millis(500),
        Duration::from_millis(1005),
    ]);

    assert_eq!(
        selection.describe_time_matches(&log.list_from(1)),
        [
            "0.50 s is in frames outside retention: only the last 2000 frames are available, the oldest (#2) at 1.01 s.",
            "1.00 s is in frames outside retention: only the last 2000 frames are available, the oldest (#2) at 1.01 s."
        ]
    );
}

#[test]
fn should_attach_a_game_image_to_the_latest_frame_and_show_only_frames_with_images() {
    let mut log = create_log(&[100, 200, 300, 400]);

    log.attach_image(4, create_image(4, 2, [255, 0, 0, 255]));
    log.record(create_frame(500, "frame at 500"));

    let numbers: Vec<usize> = log
        .list_images_from(1)
        .iter()
        .map(|(number, _)| *number)
        .collect();

    assert_eq!(numbers, [4]);
    assert_eq!(
        log.describe_image_coverage().as_deref(),
        Some(
            "Grey Hack's screenshots cover 1 of 5 frames, which is not a frame rate: the terminal draws once per game \
             frame, and the program printed 4 frames while it was still drawing the previous one, so only the later \
             frame was drawn and captured. Large frames lengthen Grey Hack's drawing. Frame times and output cover \
             every frame."
        )
    );
    assert_eq!(log.list_images_from(1).len(), 1);
    assert_eq!(create_log(&[100, 200]).list_images_from(1).len(), 2);
}

#[test]
fn should_count_printed_lines_close_to_the_tag_limit() {
    let mut log = FrameLog::default();
    let near = "<b></b>".repeat(290);

    log.record(create_frame(0, &format!("short\n{near}")));

    let statistics = log.format_statistics();

    assert!(
        statistics.contains(
            "1 printed lines are within 32 tag characters of the limit, the first frame 1 line 2"
        ),
        "{statistics}"
    );
}
