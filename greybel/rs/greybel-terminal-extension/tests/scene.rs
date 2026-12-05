use std::sync::Arc;

use greybel_terminal_extension::{
    Area, Command, CommandError, DockSide, ObjectContent, Point, Rgba, SceneKind, SceneLayer,
    SceneRectangle, ShapeArea, TerminalSize,
};
use serde_json::json;

use crate::support::reference::{step_reference_column, trace_reference_line};
use crate::support::{SceneCommand, SceneFixture, create_command, create_commands};

#[test]
fn should_apply_the_shared_scene_fixtures() {
    for fixture in SceneFixture::read_all() {
        let mut layer = SceneLayer::default();
        let mut errors = Vec::new();

        for (index, command) in fixture.commands.iter().enumerate() {
            if let Err(error) = layer.apply(command) {
                errors.push((index, error.to_string()));
            }
        }

        assert_eq!(errors, fixture.errors, "{}", fixture.name);
        assert_eq!(
            fixture.describe(&layer),
            fixture.expectation,
            "{}",
            fixture.name
        );
    }
}

#[test]
fn should_match_naive_line_and_column_reference_fixtures() {
    for fixture in SceneFixture::read_all()
        .into_iter()
        .filter(|fixture| fixture.naive_reference)
    {
        let mut layer = SceneLayer::default();
        let mut reference = SceneLayer::default();
        let mut source_heights = std::collections::BTreeMap::new();

        for command in &fixture.commands {
            layer.apply(command).expect("an image command");

            if let Command::Image { image, height, .. } = command {
                source_heights.insert(*image, *height);
            }

            if let Command::ColumnBatch {
                image,
                source,
                columns,
            } = command
            {
                for column in columns {
                    for (y, source_y) in step_reference_column(*column, source_heights[source]) {
                        reference
                            .apply(&Command::Blit {
                                image: *image,
                                source: *source,
                                area: Area {
                                    x: column.x,
                                    y,
                                    width: 1,
                                    height: 1,
                                },
                                source_area: Area {
                                    x: i32::try_from(column.source_x).expect("a small column"),
                                    y: source_y,
                                    width: 1,
                                    height: 1,
                                },
                                shade: column.shade,
                            })
                            .expect("a reference pixel");
                    }
                }
            } else if let Command::LineBatch { image, lines } = command {
                for line in lines {
                    for (x, y) in trace_reference_line(*line) {
                        reference
                            .apply(&Command::Fill {
                                image: *image,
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
                reference.apply(command).expect("an image command");
            }
        }

        let ids: Vec<u32> = layer.image_ids().collect();

        for id in ids {
            assert_eq!(
                layer.resolve_image(id),
                reference.resolve_image(id),
                "{}",
                fixture.name
            );
        }
    }
}

#[test]
fn should_compute_the_shared_region_fixture() {
    let fixtures: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("fixtures/region.json")).expect("valid fixtures");

    for fixture in fixtures {
        let window = TerminalSize::new(
            u32::try_from(fixture["window"]["width"].as_u64().expect("width")).expect("width"),
            u32::try_from(fixture["window"]["height"].as_u64().expect("height")).expect("height"),
        );
        let mut layer = SceneLayer::default();

        for command in create_commands(&fixture["commands"]) {
            layer.apply(&command).expect("a scene command");
        }

        let frame = layer.region_frame();
        let region = frame.region(window);

        assert_eq!(
            create_commands(&json!([{"Dock": {"side": fixture["dock"]}}])),
            [Command::Dock { side: frame.dock }]
        );
        assert_eq!(
            [
                region.y,
                region.width,
                region.height,
                region.text_y,
                region.text_height
            ]
            .map(f64::from),
            [
                &fixture["region"]["y"],
                &fixture["region"]["width"],
                &fixture["region"]["height"],
                &fixture["text_area"]["y"],
                &fixture["text_area"]["height"],
            ]
            .map(|value| value.as_f64().expect("a number"))
        );
        assert_eq!(region.text_size(), layer.text_size(window));
        assert_eq!(
            [region.text_size().width, region.text_size().height].map(u64::from),
            [
                &fixture["text_size"]["width"],
                &fixture["text_size"]["height"]
            ]
            .map(|value| value.as_u64().expect("a size"))
        );
    }
}

#[test]
fn should_dock_the_region_and_reserve_a_text_line() {
    let mut layer = SceneLayer::default();

    for command in create_commands(&json!([
        {"Scene": {"kind": "Flat", "area": {"x": 0, "y": 0, "width": 256, "height": 512}, "scale": 2.0, "background": 255}},
        {"Show": {}},
        {"Dock": {"side": "Bottom"}},
    ])) {
        layer.apply(&command).expect("a scene command");
    }

    let frame = layer.region_frame();
    let region = frame.region(TerminalSize::new(1000, 600));

    assert_eq!(frame.dock, DockSide::Bottom);
    assert_eq!(
        (region.y, region.height, region.text_y, region.text_height),
        (50.0, 550.0, 0.0, 34.0)
    );
}

#[test]
fn should_clip_huge_lines_before_pixel_work() {
    let mut layer = SceneLayer::default();

    for command in create_commands(&json!([
        {"Palette": {"colors": [0xffff_ffff_u32, 0xff00_00ff_u32]}},
        {"Image": {"image": 1, "width": 8, "height": 1, "hasPivot": false, "pivot": {"x": 0.0, "y": 0.0}, "pixels": vec![0; 8]}},
    ])) {
        layer.apply(&command).expect("an image command");
    }

    let start = std::time::Instant::now();

    layer
        .apply(&create_command(&json!({"LineBatch": {"image": 1, "lines": [{"x0": -2_000_000_000, "y0": 0, "x1": 2_000_000_000, "y1": 0, "color": 1}]}})))
        .expect("a clipped line");

    assert!(
        start.elapsed() < std::time::Duration::from_secs(1),
        "huge line took {:?}",
        start.elapsed()
    );
}

#[test]
fn should_retain_the_shown_frame_when_objects_change_afterwards() {
    let mut layer = SceneLayer::default();

    for command in create_commands(&json!([
        {"Palette": {"colors": [0xff00_00ff_u32, 0x00ff_00ff_u32]}},
        {"Image": {"image": 1, "width": 1, "height": 1, "hasPivot": false, "pivot": {"x": 0.0, "y": 0.0}, "pixels": [0]}},
        {"Scene": {"kind": "Flat", "area": {"x": 0, "y": 0, "width": 4, "height": 4}, "scale": 1.0, "background": 255}},
        {"Sprite": {"object": 1, "image": 1, "source": {"x": 0, "y": 0, "width": 1, "height": 1}, "hasPivot": true, "pivot": {"x": 0.0, "y": 0.0}, "placement": {"x": 0.0, "y": 0.0, "rotation": 0.0, "scaleX": 1.0, "scaleY": 1.0}, "order": 0}},
        {"Show": {}},
        {"Place": {"object": 1, "x": 2.0, "y": 2.0}},
        {"Frame": {"image": 1, "pixels": [1]}},
    ])) {
        layer.apply(&command).expect("a scene command");
    }

    let frame = layer.region_frame().scene.expect("a shown frame");

    assert_eq!(frame.objects[0].object.placement.x, 0.0);
    assert_eq!(frame.images[&1].colors[0], Rgba::from_rgba(0xff00_00ff));
}

#[test]
fn should_keep_the_frame_at_a_show_after_which_nothing_changed() {
    let mut layer = SceneLayer::default();
    let show = |layer: &mut SceneLayer| {
        layer.apply(&Command::Show).expect("a show");

        layer.region_frame().scene.expect("a shown frame")
    };

    for command in create_commands(&json!([
        {"Scene": {"kind": "Level", "area": {"x": 0, "y": 0, "width": 4, "height": 4}, "scale": 1.0, "background": 255}},
    ])) {
        layer.apply(&command).expect("a scene command");
    }

    let frame = show(&mut layer);

    layer
        .apply(&Command::Dock {
            side: DockSide::Top,
        })
        .expect("a dock");

    assert!(Arc::ptr_eq(&frame, &show(&mut layer)));

    layer
        .apply(&Command::Flash { color: 0xff00_0080 })
        .expect("a flash");

    assert!(!Arc::ptr_eq(&frame, &show(&mut layer)));
}

#[test]
fn should_refuse_objects_past_the_object_limit() {
    let mut layer = SceneCommand::create_layer();

    for object in 0..u32::try_from(SceneLayer::OBJECT_LIMIT).expect("a small limit") {
        layer
            .apply(&SceneCommand::create_segment(object, 0))
            .expect("an object within the limit");
    }

    assert_eq!(
        layer.apply(&SceneCommand::create_text(4096)),
        Err(CommandError::ObjectLimit),
        "a new object"
    );
    layer
        .apply(&SceneCommand::create_text(0))
        .expect("a replacement within the limit");
    assert_eq!(
        CommandError::ObjectLimit.to_string(),
        "a terminal has at most 4096 objects"
    );
}

#[test]
fn should_refuse_shapes_past_the_triangle_limit() {
    let mut layer = SceneCommand::create_layer();
    // A rectangle with an outline has 2 + 8 triangles.
    let rectangle = |object: u32| Command::Rectangle {
        object,
        area: ShapeArea {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        },
        fill: 0xff00_00ff,
        outline: 0xffff_ffff,
        outline_width: 0.25,
        placement: SceneCommand::IDENTITY,
        order: 0,
    };

    for object in 0..2000 {
        layer
            .apply(&rectangle(object))
            .expect("triangles within the limit");
    }

    assert_eq!(
        layer.apply(&SceneCommand::create_segment(2000, 0)),
        Err(CommandError::TriangleLimit)
    );
    layer
        .apply(&SceneCommand::create_segment(0, 0))
        .expect("a replacement with fewer triangles");
    layer
        .apply(&SceneCommand::create_segment(2000, 0))
        .expect("the triangles the replacement freed");
    assert_eq!(
        CommandError::TriangleLimit.to_string(),
        "the scene would use more than 20000 triangles"
    );
}

#[test]
fn should_refuse_images_scenes_and_tiles_past_the_memory_limit() {
    let mut layer = SceneLayer::default();

    layer.apply(&create_wide_palette()).expect("a palette");

    // 13,421,771 pixels of 5 bytes and 3 of 6, one byte below the limit.
    for id in 0..12 {
        layer
            .apply(&create_image(id, 1024, 1024, 0))
            .expect("images within the limit");
    }

    layer
        .apply(&create_image(12, 1024, 819, 0))
        .expect("an image");
    layer.apply(&create_image(13, 201, 1, 0)).expect("an image");
    layer
        .apply(&create_image(14, 3, 1, 256))
        .expect("a wide image");
    assert_eq!(layer.memory(), SceneLayer::MEMORY_LIMIT - 1);
    assert_eq!(
        layer.apply(&create_image(15, 1, 1, 0)),
        Err(CommandError::MemoryLimit(SceneLayer::MEMORY_LIMIT))
    );
    assert_eq!(
        layer.apply(&Command::Scene {
            kind: SceneKind::Flat,
            area: SceneRectangle {
                x: 0.0,
                y: 0.0,
                width: 1,
                height: 1,
            },
            scale: 1.0,
            background: 0,
        }),
        Err(CommandError::MemoryLimit(SceneLayer::MEMORY_LIMIT))
    );
    assert_eq!(
        CommandError::MemoryLimit(SceneLayer::MEMORY_LIMIT).to_string(),
        "images and the scene would use more than 67108864 bytes"
    );
}

#[test]
fn should_count_one_byte_per_index_below_256_and_no_shades_until_a_shaded_drawing() {
    let mut layer = SceneLayer::default();

    layer.apply(&create_wide_palette()).expect("a palette");
    layer
        .apply(&create_image(1, 10, 10, 255))
        .expect("an image");
    layer.apply(&create_image(2, 10, 10, 0)).expect("an image");
    layer
        .apply(&create_blit(2, 1, u8::MAX))
        .expect("an unshaded blit");

    let image = layer.image(2).expect("an image");

    assert!(!image.is_wide());
    assert!(!image.has_shades());
    assert_eq!(layer.memory(), 2 * 100 * 5);
}

#[test]
fn should_widen_the_indices_at_the_first_index_of_256_or_more() {
    let mut layer = SceneLayer::default();

    layer.apply(&create_wide_palette()).expect("a palette");
    layer.apply(&create_image(1, 10, 10, 0)).expect("an image");
    layer
        .apply(&Command::Fill {
            image: 1,
            area: Area {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            color: 255,
        })
        .expect("a fill below 256");
    assert_eq!(layer.memory(), 100 * 5);
    layer
        .apply(&Command::Fill {
            image: 1,
            area: Area {
                x: 9,
                y: 9,
                width: 1,
                height: 1,
            },
            color: 256,
        })
        .expect("a fill of 256");
    assert!(layer.image(1).expect("an image").is_wide());
    assert_eq!(layer.memory(), 100 * 6);
    layer.apply(&create_image(2, 10, 10, 0)).expect("an image");
    layer
        .apply(&create_blit(2, 1, u8::MAX))
        .expect("a blit from a wide image");
    assert!(layer.image(2).expect("an image").is_wide());
    assert_eq!(layer.memory(), 2 * 100 * 6);
    layer
        .apply(&create_image(1, 10, 10, 0))
        .expect("a narrow replacement");
    assert_eq!(layer.memory(), 100 * 5 + 100 * 6);
}

#[test]
fn should_count_a_shade_per_pixel_from_the_first_shaded_drawing() {
    let mut layer = SceneLayer::default();

    layer.apply(&create_wide_palette()).expect("a palette");

    for id in 1..=3 {
        layer.apply(&create_image(id, 10, 10, 1)).expect("an image");
    }

    layer.apply(&create_blit(2, 1, 128)).expect("a shaded blit");
    assert!(layer.image(2).expect("an image").has_shades());
    assert_eq!(layer.memory(), 3 * 100 * 5 + 100);
    layer
        .apply(&create_blit(3, 2, u8::MAX))
        .expect("a blit from a shaded image");
    assert!(layer.image(3).expect("an image").has_shades());
    assert_eq!(layer.memory(), 3 * 100 * 5 + 2 * 100);
}

#[test]
fn should_refuse_a_widening_or_shading_past_the_memory_limit() {
    let mut layer = SceneLayer::default();

    layer.apply(&create_wide_palette()).expect("a palette");

    // 13,422,060 pixels of 5 bytes and 698,372 of 6, two bytes below the limit.
    for id in 0..12 {
        layer
            .apply(&create_image(id, 1024, 1024, 0))
            .expect("images within the limit");
    }

    for (id, width, height, index) in [
        (12, 1024, 682, 256),
        (13, 2, 1, 0),
        (14, 812, 1, 0),
        (15, 4, 1, 256),
    ] {
        layer
            .apply(&create_image(id, width, height, index))
            .expect("an image");
    }

    assert_eq!(layer.memory(), SceneLayer::MEMORY_LIMIT - 2);
    layer
        .apply(&create_blit(13, 0, 128))
        .expect("2 shade bytes");
    assert_eq!(layer.memory(), SceneLayer::MEMORY_LIMIT);
    assert_eq!(
        layer.apply(&create_blit(13, 12, u8::MAX)),
        Err(CommandError::MemoryLimit(SceneLayer::MEMORY_LIMIT))
    );
    assert!(!layer.image(13).expect("an image").is_wide());
    assert_eq!(
        layer.apply(&create_blit(0, 0, 128)),
        Err(CommandError::MemoryLimit(SceneLayer::MEMORY_LIMIT))
    );
    assert!(!layer.image(0).expect("an image").has_shades());
}

fn create_wide_palette() -> Command {
    Command::Palette {
        colors: vec![0xff00_00ff; 300],
    }
}

/// An image of `width` × `height` pixels of palette index `index`.
fn create_image(image: u32, width: u32, height: u32, index: u16) -> Command {
    Command::Image {
        image,
        width,
        height,
        has_pivot: false,
        pivot: Point { x: 0.0, y: 0.0 },
        pixels: vec![index; width as usize * height as usize],
    }
}

/// Draws the top left pixel of `source` into the top left pixel of `image`.
const fn create_blit(image: u32, source: u32, shade: u8) -> Command {
    let pixel = Area {
        x: 0,
        y: 0,
        width: 1,
        height: 1,
    };

    Command::Blit {
        image,
        source,
        area: pixel,
        source_area: pixel,
        shade,
    }
}

#[test]
fn should_name_the_variant_of_every_scene_command() {
    assert_eq!(Command::Show.index(), 27);
    assert_eq!(Command::Show.name(), "show");
    assert_eq!(
        Command::find_name(45),
        Some("destroy_object"),
        "the last variant of this version"
    );
}

#[test]
fn should_follow_the_image_pivot_unless_the_object_has_its_own() {
    let source = Area {
        x: 2,
        y: 1,
        width: 4,
        height: 4,
    };
    let own = Point { x: 0.5, y: 3.0 };
    let image_pivot = Some(Point { x: 4.0, y: 5.5 });
    let sprite = ObjectContent::Sprite {
        image: 1,
        source,
        pivot: own,
        has_pivot: false,
    };
    let billboard = ObjectContent::Billboard {
        image: 1,
        source,
        pivot: own,
        has_pivot: true,
        z: 0.0,
    };

    assert_eq!(sprite.pivot(image_pivot), Point { x: 2.0, y: 4.5 });
    assert_eq!(sprite.pivot(None), own, "an image without a pivot");
    assert_eq!(billboard.pivot(image_pivot), own, "a pivot of its own");
}
