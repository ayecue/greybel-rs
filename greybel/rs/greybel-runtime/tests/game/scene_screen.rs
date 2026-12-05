use greybel_terminal_extension::Area;

use super::parity::decode_png;
use crate::support::editor::{CaptureGameTerminal, Exit, GameCapture};
use crate::support::game::run_game_image_test;
use crate::support::level_program::LevelProgram;
use crate::support::scene_parity::SceneParity;
use crate::support::{Harness, MAIN};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
/// The text of the screen layer, "AMMO 50" at 4, 84 in 8 scene pixels, whose anti-aliased edges are counted apart.
const SCREEN_TEXT: Area = Area {
    x: 2,
    y: 82,
    width: 48,
    height: 12,
};
/// Flat scenes of sprites following their images' pivots have no texts.
const NO_TEXT: Area = Area {
    x: 0,
    y: 0,
    width: 0,
    height: 0,
};

#[test]
fn should_draw_the_screen_layer_of_a_level_and_a_space_as_the_simulator_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let programs = [
            (
                "level",
                LevelProgram::create_screen_room("scene.Level", "40, 90, 40, -30", "ff000040"),
            ),
            (
                "space",
                LevelProgram::create_screen_room("scene.Space", "24, 0, 40, 0", "00000000"),
            ),
        ];
        let mut failures = Vec::new();

        for (name, source) in programs {
            let difference =
                compare_with_simulator(port, &source, &format!("screen-{name}"), SCREEN_TEXT).await;

            if let Some(failure) = difference {
                failures.push(format!("{name}: {failure}"));
            }
        }

        assert!(failures.is_empty(), "{failures:?}");
    });
}

#[test]
fn should_place_image_pivots_as_the_simulator_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let difference = compare_with_simulator(port, PIVOT_PROGRAM, "pivots", NO_TEXT).await;

        assert!(difference.is_none(), "{difference:?}");
    });
}

#[test]
#[ignore = "real-game performance measurement"]
fn measure_a_status_bar_as_screen_sprites_and_as_billboards() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = LevelProgram::create_grid(STATUS_BAR_BODY);
        let mut harness = Harness::new(&[(MAIN, source.as_str())]);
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
        let output = harness.terminal.print_log.borrow().join("\n");

        assert_eq!(exit, Ok(Exit::Completion), "{output}");

        let phases: Vec<Vec<u64>> = {
            let layouts = harness.game_layouts.borrow();
            let shows: Vec<u64> = layouts
                .iter()
                .filter(|layout| layout.show_count == Some(1))
                .filter_map(|layout| {
                    (layout.command_character_count? > 100)
                        .then_some(layout.extension_microseconds?)
                })
                .collect();

            // The last 2 × 40 shows: the screen sprites, then the billboards.
            let start = shows.len().saturating_sub(80);

            vec![
                shows[start..start + 40].to_vec(),
                shows[start + 40..].to_vec(),
            ]
        };
        let median = |samples: &[u64]| -> u64 {
            let mut sorted = samples.to_vec();

            sorted.sort_unstable();

            sorted[sorted.len() / 2]
        };

        println!(
            "STATUS_SCREEN_HOOK_MEDIAN_US={} STATUS_BILLBOARD_HOOK_MEDIAN_US={}",
            median(&phases[0]),
            median(&phases[1])
        );

        for line in output.lines().filter(|line| line.starts_with("STATUS_")) {
            println!("{line}");
        }
    });
}

/// Runs `source` in the game, compares its scene with the simulator's and returns why it differs too much, if it does;
/// the images go to `target/scene-parity/<name>`.
async fn compare_with_simulator(
    port: u16,
    source: &str,
    name: &str,
    text_area: Area,
) -> Option<String> {
    let mut harness = Harness::new(&[(MAIN, source)]);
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
    let output = harness.terminal.print_log.borrow().join("\n");

    assert_eq!(exit, Ok(Exit::Completion), "{name}: {output}");

    let screenshot = harness
        .request_on_io(&CaptureGameTerminal {
            width: WIDTH,
            height: HEIGHT,
        })
        .await
        .expect("a game screenshot");
    let image = decode_png(&screenshot.png.0);
    let parity = SceneParity::replay(&harness.terminal.print_log.borrow());
    let difference = parity.compare(&image.rgba, image.width, text_area);
    let folder = parity.save(name, &image.rgba, image.width);

    std::fs::write(folder.join("screenshot.png"), &screenshot.png.0)
        .expect("the screenshot writes");
    println!(
        "SCREEN_PARITY {name} differing {} of {} ({} outside the text), largest {}; images in {}",
        difference.count,
        difference.total,
        difference.outside_count,
        difference.largest,
        folder.display()
    );

    (difference.outside_count * 100 > difference.total * 3).then(|| {
        format!(
            "{} of {} scene pixels outside the text differ; images in {}",
            difference.outside_count,
            difference.total,
            folder.display()
        )
    })
}

/// A flat scene at a fractional position and scale: sprites following their image's pivot (of an image with one, of
/// one without, after a `set_image` to a part of another and after a `set_pivot`), one turned, and one with a pivot
/// of its own.
const PIVOT_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
greybel.init
scene.palette(["00000000", "d03030", "30a0d0", "f0f0f0", "40c040"])
pixels = scene.encode([0, 1, 2, 2, 1, 1, 2, 2, 3, 3, 4, 4, 3, 3, 4, 4])
feet = scene.Image.create(4, 4, pixels, 2, 4)
plain = scene.Image.create(4, 4, pixels)
moved = scene.Image.create(4, 4, pixels)
view = scene.Scene.create(160.5, 20.5, 64, 40, 3, "101820")
view.add_sprite(feet, 8, 16)
view.add_sprite(feet, 16, 8, null, 0, 0)
view.add_sprite(plain, 28, 9)
frame = view.add_sprite(plain, 40, 16)
frame.set_image(feet, 2, 2, 2, 2)
turned = view.add_sprite(feet, 52, 16)
turned.rotate(90)
later = view.add_sprite(moved, 8, 32)
moved.set_pivot(4, 4)
view.show
wait(1)
"#;

/// 40 frames of a Doom-style status bar drawn as screen sprites (a bar, 3 digits of ammo and 3 of health, a face and a
/// weapon), each frame changing two digits, the face and the weapon's height; then 40 frames of the same pictures as
/// billboards placed in front of the camera, which moves, with one place batch. Prints the GreyScript time per frame.
const STATUS_BAR_BODY: &str = r#"bar_image = scene.Image.create(320, 32, scene.encode([2] * 10240))
digits = []
for n in range(0, 9)
	digits.push(scene.Image.create(14, 16, scene.encode([7] * 224)))
end for
face_image = scene.Image.create(24, 30, scene.encode([7] * 720))
gun = scene.Image.create(64, 48, scene.encode([1] * 3072), 32, 48)
screen = level.screen
bar = screen.add_sprite(bar_image, 0, 168)
numbers = []
for n in range(0, 5)
	numbers.push(screen.add_sprite(digits[n], 6 + n * 16 + floor(n / 3) * 80, 176))
end for
face = screen.add_sprite(face_image, 148, 169)
weapon = screen.add_sprite(gun, 160, 168)
weapon.set_order(-1)
level.show
wait(0.5)
frames = []
for n in range(1, 40)
	start = time
	level.camera.move(64 + n * 6, 64, 41, n * 2)
	numbers[2].set_image(digits[n % 10])
	numbers[5].set_image(digits[(n * 3) % 10])
	face.set_image(face_image)
	weapon.y = 168 + n % 6
	level.place([weapon])
	level.show
	frames.push((time - start) * 1000000)
	wait(0.05)
end for
print("STATUS_SCREEN_FRAME_US=" + median(frames))
for object in numbers + [bar, face, weapon]
	object.destroy
end for
boards = [level.add_billboard(bar_image, 0, 0, 0, 0.05)]
for n in range(0, 5)
	boards.push(level.add_billboard(digits[n], 0, 0, 0, 0.05))
end for
boards.push(level.add_billboard(face_image, 0, 0, 0, 0.05))
boards.push(level.add_billboard(gun, 0, 0, 0, 0.05))
level.show
wait(0.5)
frames = []
for n in range(1, 40)
	start = time
	angle = n * 2
	x = 64 + n * 6
	level.camera.move(x, 64, 41, angle)
	forward_x = cos(angle * pi / 180)
	forward_y = sin(angle * pi / 180)
	for index in range(0, boards.len - 1)
		board = boards[index]
		across = (index - 4) * 0.8
		board.x = x + forward_x * 8 - forward_y * across
		board.y = 64 + forward_y * 8 + forward_x * across
		board.z = 41 - 3 + (index == 8) * (n % 6) * 0.05
	end for
	boards[3].set_image(digits[n % 10])
	boards[6].set_image(digits[(n * 3) % 10])
	level.place(boards)
	level.show
	frames.push((time - start) * 1000000)
	wait(0.05)
end for
print("STATUS_BILLBOARD_FRAME_US=" + median(frames))
"#;
