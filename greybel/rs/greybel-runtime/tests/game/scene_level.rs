use greybel_terminal_extension::Area;

use super::parity::decode_png;
use crate::support::editor::{CaptureGameTerminal, Exit, GameCapture};
use crate::support::game::run_game_image_test;
use crate::support::level_program::LevelProgram;
use crate::support::scene_parity::SceneParity;
use crate::support::{Harness, MAIN};

const WIDTH: u32 = 640;
/// A level has no texts, which the comparison counts apart.
const NO_TEXT: Area = Area {
    x: 0,
    y: 0,
    width: 0,
    height: 0,
};
const HEIGHT: u32 = 360;
/// Camera positions and flashes of the room: from its west side facing east, from its southwest corner facing
/// northeast past the pillar, and from its northeast corner facing southwest with a red flash.
const ROOM_VIEWS: [(&str, &str, &str); 3] = [
    ("west", "24, 0, 40, 0", "00000000"),
    ("southwest", "40, 90, 40, -30", "00000000"),
    ("northeast", "230, -100, 48, 150", "ff000040"),
];

/// Camera positions of the space: level from the west, looking 25° up from the southwest under the ceiling's edge,
/// and looking 35° down at the crates from above the northeast corner.
const SPACE_VIEWS: [(&str, &str); 3] = [
    ("west", "24, 0, 40, 0"),
    ("pitch-up", "40, 90, 30, -30, null, 25"),
    ("pitch-down", "230, -100, 80, 150, 70, -35"),
];

#[test]
fn should_draw_a_level_as_the_simulator_from_several_camera_positions_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut failures = Vec::new();

        for (name, camera, flash) in ROOM_VIEWS {
            let source = LevelProgram::create_room(camera, flash);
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
            let difference = parity.compare(&image.rgba, image.width, NO_TEXT);
            let folder = parity.save(&format!("level-{name}"), &image.rgba, image.width);

            std::fs::write(folder.join("screenshot.png"), &screenshot.png.0)
                .expect("the screenshot writes");
            println!(
                "LEVEL_PARITY {name} differing {} of {}, largest {}; images in {}",
                difference.count,
                difference.total,
                difference.largest,
                folder.display()
            );

            if difference.count * 100 > difference.total * 3 {
                failures.push(format!(
                    "{name}: {} of {} scene pixels differ; images in {}",
                    difference.count,
                    difference.total,
                    folder.display()
                ));
            }
        }

        assert!(failures.is_empty(), "{failures:?}");
    });
}

#[test]
fn should_draw_a_space_as_the_simulator_from_several_camera_positions_and_pitches_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut failures = Vec::new();

        for (name, camera) in SPACE_VIEWS {
            let source = LevelProgram::create_space(camera);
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
            let difference = parity.compare(&image.rgba, image.width, NO_TEXT);
            let folder = parity.save(&format!("space-{name}"), &image.rgba, image.width);

            std::fs::write(folder.join("screenshot.png"), &screenshot.png.0)
                .expect("the screenshot writes");
            println!(
                "SPACE_PARITY {name} differing {} of {}, largest {}; images in {}",
                difference.count,
                difference.total,
                difference.largest,
                folder.display()
            );

            if difference.count * 100 > difference.total * 3 {
                failures.push(format!(
                    "{name}: {} of {} scene pixels differ; images in {}",
                    difference.count,
                    difference.total,
                    folder.display()
                ));
            }
        }

        assert!(failures.is_empty(), "{failures:?}");
    });
}

#[test]
fn should_draw_only_after_a_show_that_changed_the_level_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = LevelProgram::create_grid(UNCHANGED_SHOW_BODY);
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

        let times: Vec<(u32, u64)> = harness
            .game_layouts
            .borrow()
            .iter()
            .filter(|layout| layout.show_count == Some(1))
            .filter_map(|layout| {
                Some((
                    layout.command_character_count?,
                    layout.extension_microseconds?,
                ))
            })
            .collect();

        // The last 40 shows: 20 that move the camera, then 20 that only show.
        assert!(times.len() >= 41, "shows: {times:?}");

        let start = times.len() - 40;
        let median = |phase: &[(u32, u64)]| -> u64 {
            let mut samples: Vec<u64> = phase.iter().map(|(_, time)| *time).collect();

            samples.sort_unstable();

            samples[samples.len() / 2]
        };
        let changed = median(&times[start..start + 20]);
        let unchanged = median(&times[start + 20..start + 40]);

        println!(
            "LEVEL_SHOW_CHANGED_MEDIAN_US={changed} LEVEL_SHOW_UNCHANGED_MEDIAN_US={unchanged}"
        );
        assert!(
            unchanged * 4 < changed,
            "an unchanged show costs {unchanged} µs, a changed one {changed} µs: {times:?}"
        );
    });
}

#[test]
#[ignore = "real-game performance measurement"]
fn measure_level_and_place_batch_costs() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = LevelProgram::create_grid(MEASURE_BODY);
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

        let mut times: Vec<u64> = harness
            .game_layouts
            .borrow()
            .iter()
            .filter(|layout| layout.show_count == Some(1))
            .filter_map(|layout| {
                (layout.command_character_count? > 100).then_some(layout.extension_microseconds?)
            })
            .skip(1)
            .take(60)
            .collect();

        times.sort_unstable();
        println!("LEVEL_HOOK_US={times:?}");
        println!("LEVEL_HOOK_MEDIAN_US={}", times[times.len() / 2]);

        for line in output.lines().filter(|line| line.starts_with("LEVEL_")) {
            println!("{line}");
        }

        for (name, length) in
            LevelProgram::list_place_line_lengths(&harness.terminal.print_log.borrow())
        {
            println!("LINE_{name}_CHARS={length}");
        }
    });
}

/// 20 frames that move the camera, then 20 that only show.
const UNCHANGED_SHOW_BODY: &str = r#"for n in range(1, 20)
	level.camera.move(64 + n * 8, 64, 41, n * 3)
	level.show
	wait(0.1)
end for
for n in range(1, 20)
	level.show
	wait(0.1)
end for
wait(0.3)
"#;

/// 60 frames that move the camera and the 20 billboards with one place batch; then the GreyScript time per frame of
/// moving 50 and 200 objects in a flat scene, in a level and in a space (sprites, billboards and meshes): setting their fields and one place batch, against a move
/// per object, each with its show timed apart.
const MEASURE_BODY: &str = r#"frames = []
for n in range(1, 60)
	start = time
	level.camera.move(64 + n * 12, 64 + (n % 20) * 6, 41, n * 4)
	for imp in imps
		imp.x += 2
	end for
	level.place(imps)
	level.show
	frames.push((time - start) * 1000000)
	wait(0.05)
end for
print("LEVEL_FRAME_US=" + median(frames))
wait(0.5)
level.destroy
ball = scene.Image.create(8, 8, scene.encode([1, 2, 3, 1, 2, 3, 1, 2] * 8))
// Per frame: setting the fields, the place call, its show; the loop of moves (with the same arithmetic), its show.
measure = function(view, objects, kind, count)
	fields = []
	places = []
	place_shows = []
	moves = []
	move_shows = []
	for n in range(1, 30)
		start = time
		for i in range(0, count - 1)
			object = objects[i]
			object.x = (i * 13 + n) % 312
			object.y = (i * 7 + n) % 192
		end for
		fields.push((time - start) * 1000000)
		start = time
		view.place(objects)
		places.push((time - start) * 1000000)
		start = time
		view.show
		place_shows.push((time - start) * 1000000)
		wait(0.05)
		start = time
		if kind == "FLAT" then
			for i in range(0, count - 1)
				objects[i].move((i * 13 + n + 1) % 312, (i * 7 + n + 1) % 192)
			end for
		else
			for i in range(0, count - 1)
				objects[i].move((i * 13 + n + 1) % 312, (i * 7 + n + 1) % 192, 0)
			end for
		end if
		moves.push((time - start) * 1000000)
		start = time
		view.show
		move_shows.push((time - start) * 1000000)
		wait(0.05)
	end for
	prefix = "LEVEL_" + kind + "_" + count + "_"
	print(prefix + "FIELDS_US=" + median(fields) + " " + prefix + "PLACE_US=" + median(places) + " " + prefix + "PLACE_SHOW_US=" + median(place_shows) + " " + prefix + "MOVES_US=" + median(moves) + " " + prefix + "MOVE_SHOW_US=" + median(move_shows))
end function
for count in [50, 200]
	view = scene.Scene.create(0, 0, 320, 200, 1)
	sprites = []
	for i in range(0, count - 1)
		sprites.push(view.add_sprite(ball, (i * 13) % 312, (i * 7) % 192))
	end for
	view.show
	measure(view, sprites, "FLAT", count)
	view.destroy
	level = scene.Level.create(0, 0, 320, 200, 1)
	billboards = []
	for i in range(0, count - 1)
		billboards.push(level.add_billboard(ball, (i * 13) % 312, (i * 7) % 192, 0))
	end for
	level.show
	measure(level, billboards, "BILLBOARD", count)
	level.destroy
	space = scene.Space.create(0, 0, 320, 200, 1)
	meshes = []
	for i in range(0, count - 1)
		meshes.push(space.add_mesh([[0, 0, 0, 0, 0], [4, 0, 0, 8, 0], [0, 4, 0, 0, 8], [0, 0, 4, 8, 8]], [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]], ball, (i * 13) % 312, (i * 7) % 192, 0))
	end for
	space.show
	measure(space, meshes, "MESH", count)
	space.destroy
end for
"#;
