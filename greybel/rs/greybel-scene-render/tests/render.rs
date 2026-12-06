use std::sync::Arc;

use greybel_scene_render::{SceneRender, TextRaster};
use greybel_terminal_extension::{Command, DockSide, RegionLayout, Rgba};

use crate::support::ReferenceScene;

#[test]
fn should_draw_the_reference_scenes_exactly() {
    for scene in ReferenceScene::create_all() {
        let frame = ReferenceScene::show(40, 24, &scene.commands);

        scene.verify(40, 24, &SceneRender::render(&frame));
    }
}

#[test]
fn should_fill_an_empty_scene_with_its_opaque_background() {
    let frame = ReferenceScene::show(3, 2, &[]);

    assert_eq!(
        SceneRender::render(&frame),
        vec![Rgba::from_rgba(0x1020_30ff); 6]
    );
}

#[test]
fn should_draw_a_frame_once_and_share_its_pixels() {
    let frame = ReferenceScene::show(2, 2, &[]);

    assert!(Arc::ptr_eq(
        &SceneRender::pixels(&frame),
        &SceneRender::pixels(&frame)
    ));
}

#[test]
fn should_draw_pixels_whose_centers_are_inside_a_shape() {
    let frame = ReferenceScene::show(
        4,
        1,
        &[Command::Rectangle {
            object: 1,
            area: ReferenceScene::create_shape_area(0.5, 0.0, 1.5, 1.0),
            fill: ReferenceScene::WHITE,
            outline: 0,
            outline_width: 0.0,
            placement: ReferenceScene::create_placement(0.0, 0.0, 0.0, 1.0, 1.0),
            order: 0,
        }],
    );
    let pixels = SceneRender::render(&frame);

    // From 0.5 to 2.0 pixels covers the centers of pixels 0 and 1.
    assert_eq!(
        pixels.iter().map(|color| color.r).collect::<Vec<_>>(),
        [0xff, 0xff, 0x10, 0x10]
    );
}

#[test]
fn should_draw_texts_in_the_terminal_font() {
    let image = TextRaster::draw("HP 100", 16).expect("a text coverage");
    let frame = ReferenceScene::show(
        64,
        24,
        &[Command::Text {
            object: 1,
            text: "HP 100".to_owned(),
            size: 16,
            color: ReferenceScene::WHITE,
            placement: ReferenceScene::create_placement(2.0, 2.0, 0.0, 1.0, 1.0),
            order: 0,
        }],
    );
    let bright_pixels: Vec<usize> = SceneRender::render(&frame)
        .iter()
        .enumerate()
        .filter(|(_, color)| color.r > 0x80)
        .map(|(index, _)| index)
        .collect();

    assert!(
        image.width > 16 && image.height >= 16,
        "{} × {}",
        image.width,
        image.height
    );
    assert!(!bright_pixels.is_empty());
    assert!(
        bright_pixels
            .iter()
            .all(|&index| index % 64 >= 2 && index / 64 >= 2)
    );
}

#[test]
fn should_compose_the_scene_at_its_scale_in_the_docked_region() {
    let mut model = greybel_terminal_extension::SceneModel::default();

    for command in [
        Command::Scene {
            kind: greybel_terminal_extension::SceneKind::Flat,
            area: greybel_terminal_extension::SceneRectangle {
                x: 1.0,
                y: 1.0,
                width: 2,
                height: 1,
            },
            scale: 2.0,
            background: 0xff00_00ff,
        },
        Command::Show,
        Command::Dock {
            side: DockSide::Top,
        },
    ] {
        model.apply(&command).expect("a scene command");
    }

    let mut rgba = [0, 0, 0, 255].repeat(6 * 60);

    SceneRender::compose(&model.region_layout(), &mut rgba, 6, 60, 1.0);

    let red: Vec<(usize, usize)> = (0..(6 * 60))
        .filter(|index| rgba[index * 4] == 255)
        .map(|index| (index % 6, index / 6))
        .collect();

    assert_eq!(
        red,
        [
            (1, 1),
            (2, 1),
            (3, 1),
            (4, 1),
            (1, 2),
            (2, 2),
            (3, 2),
            (4, 2)
        ]
    );
    SceneRender::compose(&RegionLayout::new(), &mut rgba, 6, 60, 1.0);
}

#[test]
fn should_compose_a_scene_at_a_fractional_position_on_the_pixels_whose_centers_it_covers() {
    let mut model = greybel_terminal_extension::SceneModel::default();

    for command in [
        Command::Scene {
            kind: greybel_terminal_extension::SceneKind::Flat,
            area: greybel_terminal_extension::SceneRectangle {
                x: 0.5,
                y: 1.5,
                width: 2,
                height: 1,
            },
            scale: 1.5,
            background: 0xff00_00ff,
        },
        Command::Show,
    ] {
        model.apply(&command).expect("a scene command");
    }

    let mut rgba = [0, 0, 0, 255].repeat(6 * 60);

    SceneRender::compose(&model.region_layout(), &mut rgba, 6, 60, 1.0);

    let red: Vec<(usize, usize)> = (0..(6 * 60))
        .filter(|index| rgba[index * 4] == 255)
        .map(|index| (index % 6, index / 6))
        .collect();

    assert_eq!(red, [(0, 1), (1, 1), (2, 1), (0, 2), (1, 2), (2, 2)]);
}

#[test]
fn should_draw_a_sprite_following_its_image_pivot_as_one_with_that_pivot() {
    let source = ReferenceScene::create_area(0, 0, 4, 4);
    let part = ReferenceScene::create_area(2, 1, 2, 3);
    let pivot = ReferenceScene::create_point(3.5, 2.0);
    let palette = ReferenceScene::create_image_commands(1)[0].clone();
    let image_pivot_view = ReferenceScene::show(
        16,
        16,
        &[
            palette.clone(),
            ReferenceScene::create_image(1, Some(pivot)),
            ReferenceScene::create_sprite(1, 1, source, None, 8.0, 8.0),
            ReferenceScene::create_sprite(2, 1, part, None, 3.0, 12.0),
        ],
    );
    let own = ReferenceScene::show(
        16,
        16,
        &[
            palette,
            ReferenceScene::create_image(1, None),
            ReferenceScene::create_sprite(1, 1, source, Some(pivot), 8.0, 8.0),
            ReferenceScene::create_sprite(
                2,
                1,
                part,
                Some(ReferenceScene::create_point(1.5, 1.0)),
                3.0,
                12.0,
            ),
        ],
    );

    assert_eq!(
        SceneRender::render(&image_pivot_view),
        SceneRender::render(&own)
    );
}
