use super::parity::{decode_png, measure_rows};
use crate::support::editor::{CaptureGameTerminal, Exit, GameCapture};
use crate::support::game::run_game_image_test;
use crate::support::{Harness, MAIN};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;

#[test]
fn should_capture_screenshots_and_frames_from_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(
            MAIN,
            "print(\"first\")\nwait(0.1)\nprint(\"second\")\nwait(0.1)",
        )]);
        let launch = harness.launch_in_game_with_capture(
            port,
            false,
            Some(GameCapture {
                width: WIDTH,
                height: HEIGHT,
                frames: true,
            }),
        );

        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let screenshot = harness
            .request_on_io(&CaptureGameTerminal {
                width: WIDTH,
                height: HEIGHT,
            })
            .await
            .expect("a game screenshot");

        assert_eq!(count_rows(&screenshot.png.0), 2, "first and second");

        let frames = harness.game_frames.borrow();

        assert!(frames.len() >= 2, "game frames: {}", frames.len());
        assert!(
            frames
                .windows(2)
                .all(|pair| pair[0].time_microseconds <= pair[1].time_microseconds)
        );

        assert_eq!(
            count_rows(&frames[0].png.0),
            1,
            "the first frame shows first"
        );
        assert_eq!(count_rows(&frames[frames.len() - 1].png.0), 2);
    });
}

#[test]
fn should_report_how_long_the_terminal_took_to_draw_each_output_batch() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(
            MAIN,
            "print(\"first\")\nwait(0.3)\nprint(\"<mark=#f00>\" + \"second \" * 30)\nwait(0.3)",
        )]);
        let launch = harness.launch_in_game_with_capture(
            port,
            false,
            Some(GameCapture {
                width: WIDTH,
                height: HEIGHT,
                frames: false,
            }),
        );

        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let layouts = harness.game_layouts.borrow();
        let character_counts: Vec<u32> = layouts
            .iter()
            .map(|layout| layout.character_count)
            .collect();

        assert_eq!(character_counts, [5, 221], "{layouts:?}");
        assert!(
            layouts.iter().all(|layout| layout.layout_microseconds > 0),
            "{layouts:?}"
        );
    });
}

#[test]
fn should_capture_a_screenshot_of_a_program_that_ends_at_once() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(MAIN, "print(\"only\")")]);
        let launch = harness.launch_in_game_with_capture(
            port,
            false,
            Some(GameCapture {
                width: WIDTH,
                height: HEIGHT,
                frames: false,
            }),
        );

        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let screenshot = harness
            .request_on_io(&CaptureGameTerminal {
                width: WIDTH,
                height: HEIGHT,
            })
            .await
            .expect("a game screenshot");

        assert_eq!(count_rows(&screenshot.png.0), 1);
    });
}

fn count_rows(png: &[u8]) -> usize {
    let image = decode_png(png);

    assert_eq!((image.width, image.height), (WIDTH, HEIGHT));

    measure_rows(&image).len()
}
