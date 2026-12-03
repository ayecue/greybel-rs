use super::parity::{decode_png, measure_rows};
use crate::support::editor::{CaptureGameTerminal, Exit, GameCapture};
use crate::support::game::run_game_program_feature_test;
use crate::support::{Harness, MAIN};

#[test]
fn should_hide_the_init_request_in_a_vanilla_game_terminal() {
    run_game_program_feature_test(env!("CARGO_TARGET_TMPDIR"), "", |port| async move {
        let source = "#import greybel from \"greybel:util\"\nprint(\"available \" + greybel.init)";
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game_with_capture(
            port,
            false,
            Some(GameCapture {
                width: 640,
                height: 360,
                frames: false,
            }),
        );
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));
        assert_eq!(
            harness.terminal.print_log.borrow().last().unwrap(),
            "available 0"
        );

        let screenshot = harness
            .request_on_io(&CaptureGameTerminal {
                width: 640,
                height: 360,
            })
            .await
            .expect("a game screenshot");
        let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("vanilla-probe.png");

        std::fs::write(path, &screenshot.png.0).expect("writes the probe screenshot");

        let rows = measure_rows(&decode_png(&screenshot.png.0));

        assert_eq!(rows.len(), 1, "only the program output has text: {rows:?}");
    });
}
