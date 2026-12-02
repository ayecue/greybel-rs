use greybel_terminal_extension::{Area, CanvasLayer, Command, DockSide, Line, TerminalSize};
use serde_json::json;

use crate::support::{CanvasFixture, create_command, create_commands};

#[test]
fn should_compute_the_shared_region_fixture() {
    let fixtures: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../fixtures/region.json")).expect("valid fixtures");

    for fixture in fixtures {
        let window = TerminalSize::new(
            u32::try_from(fixture["window"]["width"].as_u64().expect("width")).expect("width"),
            u32::try_from(fixture["window"]["height"].as_u64().expect("height")).expect("height"),
        );
        let mut layer = CanvasLayer::default();

        for command in create_commands(&fixture["commands"]) {
            layer.apply(&command).expect("a drawing command");
        }

        let scene = layer.scene();
        let region = scene.region(window);

        assert_eq!(
            create_commands(&json!([{"Dock": {"side": fixture["dock"]}}])),
            [Command::Dock { side: scene.dock }]
        );
        assert_eq!(
            f64::from(region.y),
            fixture["region"]["y"].as_f64().unwrap()
        );
        assert_eq!(
            f64::from(region.width),
            fixture["region"]["width"].as_f64().unwrap()
        );
        assert_eq!(
            f64::from(region.height),
            fixture["region"]["height"].as_f64().unwrap()
        );
        assert_eq!(
            f64::from(region.text_y),
            fixture["text_area"]["y"].as_f64().unwrap()
        );
        assert_eq!(
            f64::from(region.text_height),
            fixture["text_area"]["height"].as_f64().unwrap()
        );
        assert_eq!(region.text_size(), layer.text_size(window));
        assert_eq!(
            u64::from(region.text_size().width),
            fixture["text_size"]["width"].as_u64().unwrap()
        );
        assert_eq!(
            u64::from(region.text_size().height),
            fixture["text_size"]["height"].as_u64().unwrap()
        );
    }
}

#[test]
fn should_dock_the_region_and_reserve_a_text_line() {
    let mut layer = CanvasLayer::default();

    for command in create_commands(&json!([
        {"Palette": {"colors": [0xffff_ffff_u32]}},
        {"Canvas": {"canvas": 1, "area": {"x": 0, "y": 0, "width": 256, "height": 512}, "scale": 512}},
        {"Fill": {"canvas": 1, "area": {"x": 0, "y": 0, "width": 256, "height": 512}, "color": 0}},
        {"Present": {"canvas": 1}},
        {"Dock": {"side": "Bottom"}},
    ])) {
        layer.apply(&command).expect("a drawing command");
    }

    let scene = layer.scene();
    let region = scene.region(TerminalSize::new(1000, 600));

    assert_eq!(scene.dock, DockSide::Bottom);
    assert_eq!(
        (region.y, region.height, region.text_y, region.text_height),
        (24.0, 576.0, 0.0, 24.0)
    );
}

#[test]
fn should_draw_the_shared_canvas_fixtures() {
    for fixture in CanvasFixture::read_all() {
        let mut layer = CanvasLayer::default();
        let mut errors = Vec::new();

        for (index, command) in fixture.commands.iter().enumerate() {
            if let Err(error) = layer.apply(command) {
                errors.push((index, error.to_string()));
            }
        }

        assert_eq!(errors, fixture.errors, "{}", fixture.name);
        assert_eq!(
            CanvasFixture::describe(&layer.scene()),
            fixture.placements,
            "{}",
            fixture.name
        );
    }
}

#[test]
fn should_match_naive_line_reference_fixtures() {
    for fixture in CanvasFixture::read_all()
        .into_iter()
        .filter(|fixture| fixture.naive_reference)
    {
        let mut layer = CanvasLayer::default();
        let mut reference = CanvasLayer::default();

        for command in fixture.commands {
            layer.apply(&command).expect("a drawing command");

            if let Command::LineBatch { canvas, lines } = command {
                for line in lines {
                    for (x, y) in trace_reference_line(line) {
                        reference
                            .apply(&Command::Fill {
                                canvas,
                                area: Area {
                                    x,
                                    y,
                                    width: 1,
                                    height: 1,
                                },
                                color: line.color,
                            })
                            .expect("a reference pixel");
                    }
                }
            } else {
                reference.apply(&command).expect("a drawing command");
            }
        }

        assert_eq!(layer.scene(), reference.scene(), "{}", fixture.name);
    }
}

#[test]
fn should_clip_huge_lines_before_pixel_work() {
    let mut layer = CanvasLayer::default();

    for command in create_commands(&json!([
        {"Palette": {"colors": [0xffff_ffff_u32, 0xff00_00ff_u32]}},
        {"Canvas": {"canvas": 1, "area": {"x": 0, "y": 0, "width": 8, "height": 1}, "scale": 256}},
    ])) {
        layer.apply(&command).expect("a drawing command");
    }

    let start = std::time::Instant::now();

    layer
        .apply(&create_command(&json!({"LineBatch": {"canvas": 1, "lines": [{"x0": -2_000_000_000, "y0": 0, "x1": 2_000_000_000, "y1": 0, "color": 1}]}})))
        .expect("a clipped line");

    assert!(
        start.elapsed() < std::time::Duration::from_secs(1),
        "huge line took {:?}",
        start.elapsed()
    );
}

fn trace_reference_line(line: Line) -> Vec<(i32, i32)> {
    let mut points = Vec::new();
    let mut x = line.x0;
    let mut y = line.y0;
    let dx = (i64::from(line.x1) - i64::from(line.x0)).abs();
    let dy = (i64::from(line.y1) - i64::from(line.y0)).abs();
    let step_x = match line.x0.cmp(&line.x1) {
        std::cmp::Ordering::Less => 1,
        std::cmp::Ordering::Greater => -1,
        std::cmp::Ordering::Equal => 0,
    };
    let step_y = match line.y0.cmp(&line.y1) {
        std::cmp::Ordering::Less => 1,
        std::cmp::Ordering::Greater => -1,
        std::cmp::Ordering::Equal => 0,
    };

    if dx >= dy {
        let mut error = dx / 2;

        loop {
            points.push((x, y));
            if x == line.x1 {
                break;
            }

            x += step_x;
            error -= dy;
            if error < 0 {
                y += step_y;
                error += dx;
            }
        }
    } else {
        let mut error = dy / 2;

        loop {
            points.push((x, y));
            if y == line.y1 {
                break;
            }

            y += step_y;
            error -= dx;
            if error < 0 {
                x += step_x;
                error += dy;
            }
        }
    }

    points
}

#[test]
fn should_compose_scaled_placements_over_an_image() {
    let mut layer = CanvasLayer::default();

    for command in create_commands(&json!([
        {"Palette": {"colors": [0xff00_00ff_u32, 0x0000_0000_u32]}},
        {"Canvas": {"canvas": 1, "area": {"x": 1, "y": 1, "width": 2, "height": 1}, "scale": 512}},
        {"Frame": {"canvas": 1, "pixels": [0, 1]}},
        {"Present": {"canvas": 1}},
    ])) {
        layer.apply(&command).expect("a drawn command");
    }

    let mut rgba = [0, 0, 0, 255].repeat(6 * 30);

    layer.scene().compose(&mut rgba, 6, 30, 1.0);

    let red: Vec<(usize, usize)> = (0..(6 * 30))
        .filter(|index| rgba[index * 4] == 255)
        .map(|index| (index % 6, index / 6))
        .collect();

    assert_eq!(red, [(1, 1), (2, 1), (1, 2), (2, 2)]);
}

#[test]
fn should_clip_the_region_away_from_the_text_area() {
    let mut layer = CanvasLayer::default();

    for command in create_commands(&json!([
        {"Palette": {"colors": [0x0000_ffff_u32, 0xff00_00ff_u32]}},
        {"Canvas": {"canvas": 1, "area": {"x": 0, "y": -1, "width": 1, "height": 2}, "scale": 256}},
        {"Frame": {"canvas": 1, "pixels": [0, 1]}},
        {"Present": {"canvas": 1}},
        {"Dock": {"side": "Bottom"}},
    ])) {
        layer.apply(&command).expect("a drawing command");
    }

    let mut rgba = [0, 0, 0, 255].repeat(30);

    layer.scene().compose(&mut rgba, 1, 30, 1.0);

    assert_eq!(&rgba[28 * 4..29 * 4], [0, 0, 0, 255]);
    assert_eq!(&rgba[29 * 4..30 * 4], [255, 0, 0, 255]);
}

#[test]
fn should_change_canvas_version_on_present_and_recreate() {
    let mut layer = CanvasLayer::default();

    for command in create_commands(&json!([
        {"Palette": {"colors": [0xff00_00ff_u32]}},
        {"Canvas": {"canvas": 1, "area": {"x": 0, "y": 0, "width": 1, "height": 1}, "scale": 256}},
        {"Frame": {"canvas": 1, "pixels": [0]}},
        {"Present": {"canvas": 1}},
    ])) {
        layer.apply(&command).expect("a drawn command");
    }

    let first = layer.scene().placements[0].version;

    assert_eq!(layer.scene().placements[0].version, first);
    layer
        .apply(&create_command(&json!({"Present": {"canvas": 1}})))
        .expect("a present");
    assert_ne!(layer.scene().placements[0].version, first);

    let previous = layer.scene().placements[0].version;

    layer
        .apply(&create_command(&json!({"Canvas": {"canvas": 1, "area": {"x": 0, "y": 0, "width": 1, "height": 1}, "scale": 256}})))
        .expect("a new canvas");
    layer
        .apply(&create_command(&json!({"Present": {"canvas": 1}})))
        .expect("a present");
    assert_ne!(layer.scene().placements[0].version, previous);
}

#[test]
fn should_refuse_canvas_entries_beyond_the_memory_limit() {
    let mut layer = CanvasLayer::default();

    layer
        .apply(&create_command(&json!({"Canvas": {"canvas": 1, "area": {"x": 0, "y": 0, "width": 4096, "height": 512}, "scale": 256}})))
        .expect("16 MiB of buffers");

    let error = layer
        .apply(&create_command(&json!({"Canvas": {"canvas": 2, "area": {"x": 0, "y": 0, "width": 1, "height": 1}, "scale": 256}})))
        .expect_err("over 16 MiB");

    assert_eq!(
        error.to_string(),
        "canvas and image buffers would use more than 16777216 bytes"
    );
}

#[test]
fn should_count_eight_bytes_per_canvas_pixel_and_four_per_image_pixel() {
    let mut layer = CanvasLayer::default();

    for command in create_commands(&json!([
        {"Palette": {"colors": [0xff00_00ff_u32]}},
        {"Canvas": {"canvas": 1, "area": {"x": 0, "y": 0, "width": 3, "height": 2}, "scale": 256}},
        {"Image": {"image": 1, "width": 2, "height": 2, "pixels": [0, 0, 0, 0]}},
    ])) {
        layer.apply(&command).expect("a drawing command");
    }

    assert_eq!(layer.memory(), 3 * 2 * 8 + 2 * 2 * 4);
}
