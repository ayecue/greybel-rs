use greybel_terminal_extension::{Command, CommandLine, DockSide};
use greyhack_text_mesh_assets::{TERMINAL_TEXT, TERMINAL_THEME};
use text_mesh_webgl::Vertex;

use crate::support::create_output;
use crate::support::service::page::{LineLimits, Material, Scene, Scroll, Textures};
use crate::support::service::{TerminalHarness, create_scene_commands};

#[test]
fn should_give_the_page_every_atlas_of_the_fonts_and_the_sprite_sheet() {
    let harness = TerminalHarness::new();
    let atlases: usize = TERMINAL_TEXT
        .font_set
        .fonts
        .iter()
        .map(|font| font.atlas.map_or(0, |atlas| usize::from(atlas.count)))
        .sum();

    let response_future = harness.page.send(&Textures {}).expect("sent");
    let textures = harness.wait(response_future).expect("textures");

    let sheet = TERMINAL_TEXT.sprite_sheet;

    assert_eq!(
        (
            textures.atlases.len(),
            textures.sprite_sheet.width,
            textures.sprite_sheet.rgba.len()
        ),
        (atlases, u32::from(sheet.width), sheet.rgba.len())
    );
    for atlas in &textures.atlases {
        assert_eq!(atlas.alpha.len(), (atlas.width * atlas.height) as usize);
    }
}

#[test]
fn should_request_the_page_to_draw_again_when_the_output_changes() {
    let harness = TerminalHarness::new();

    harness.print("hello");

    assert_eq!(harness.redraws.get(), 1);
}

#[test]
fn should_send_the_shown_text_without_command_lines_after_each_output_batch() {
    let harness = TerminalHarness::new();

    harness.print("one");
    harness.print(&format!(
        "{}\ntwo",
        CommandLine::write_commands(&[Command::Show])
    ));

    assert_eq!(
        *harness.screen_texts.borrow(),
        [
            "one\n",
            "one\nterminal extension: command 0 (show): there is no scene\ntwo\n"
        ]
    );
}

#[test]
fn should_draw_the_output_in_device_pixels_with_the_games_sampling() {
    let harness = TerminalHarness::new();

    harness.print("hello");

    let scene = harness.draw();

    let background = TERMINAL_THEME.background;

    assert_eq!(
        (
            scene.frame.width,
            scene.frame.height,
            scene.frame.projection.len(),
            scene.frame.samples.len(),
            scene.frame.anisotropy,
            [
                scene.frame.background.r,
                scene.frame.background.g,
                scene.frame.background.b
            ],
        ),
        (
            2000,
            600,
            16,
            2,
            16,
            [background.r, background.g, background.b]
        )
    );
    assert!(
        scene
            .meshes
            .iter()
            .any(|mesh| matches!(mesh.material, Material::Font { .. }))
    );
    for mesh in &scene.meshes {
        assert!(!mesh.vertices.is_empty());
        assert_eq!(mesh.vertices.len() % (4 * Vertex::STRIDE), 0);
    }
}

#[test]
fn should_carry_and_compose_the_shown_placements() {
    let harness = TerminalHarness::new();

    harness.print(&create_scene_commands());

    let scene = harness.draw();
    let placement = &scene.placements[0];

    assert_eq!(scene.placements.len(), 1);
    assert_eq!(
        (
            placement.id,
            placement.version,
            placement.x,
            placement.y,
            placement.width,
            placement.height,
            placement.scale,
            placement.rgba.as_ref(),
        ),
        (
            1,
            1,
            3,
            4,
            2,
            1,
            1.5,
            [255, 0, 0, 255, 0, 255, 0, 255].as_slice(),
        )
    );

    let image = harness.paint();
    let pixel = |x, y| {
        let offset = (y * image.width as usize + x) * 4;

        &image.rgba[offset..offset + 4]
    };

    assert_eq!(image.placements, scene.placements);
    assert_eq!(pixel(6, 8), [255, 0, 0, 255]);
    assert_eq!(pixel(9, 8), [0, 255, 0, 255]);

    let region = scene.region.expect("a region");

    assert_eq!(
        (
            region.y,
            region.width,
            region.height,
            region.text_y,
            region.text_height
        ),
        (0.0, 1000.0, 5.5, 21.5, 278.5)
    );
}

#[test]
fn should_offset_the_region_to_the_bottom() {
    let harness = TerminalHarness::new();

    harness.print(&format!(
        "{}\n{}",
        CommandLine::write_commands(&[Command::Dock {
            side: DockSide::Bottom
        }]),
        create_scene_commands()
    ));

    let scene = harness.draw();
    let region = scene.region.expect("a region");

    assert_eq!(
        (region.y, region.height, region.text_y, region.text_height),
        (294.5, 5.5, 0.0, 278.5)
    );

    let image = harness.paint();
    let offset = (597 * image.width as usize + 6) * 4;

    assert_eq!(&image.rgba[offset..offset + 4], [255, 0, 0, 255]);
}

#[test]
fn should_not_follow_new_output_while_scroll_is_locked() {
    let harness = TerminalHarness::new();

    harness.print(&create_output(40));

    let before = harness.draw();

    harness.print(&CommandLine::write_commands(&[Command::ScrollLock {
        is_locked: true,
    }]));
    harness.print(&create_output(40));

    let scroll_lock_view = harness.draw();

    assert_eq!(scroll_lock_view.meshes, before.meshes);

    harness.page.send(&Scroll { delta: -200.0 }).expect("sent");

    assert_ne!(harness.draw().meshes, scroll_lock_view.meshes);
}

#[test]
fn should_draw_nothing_before_the_program_prints() {
    let harness = TerminalHarness::new();

    let scene = harness.draw();

    assert!(scene.meshes.is_empty());
}

#[test]
fn should_draw_what_it_was_scrolled_to() {
    let harness = TerminalHarness::new();

    harness.print(&create_output(40));

    let following_scene = harness.draw();

    harness.page.send(&Scroll { delta: -200.0 }).expect("sent");

    let scrolled_scene = harness.draw();

    assert_ne!(scrolled_scene.meshes, following_scene.meshes);
}

#[test]
fn should_draw_long_lines_cut_by_the_line_limits_set() {
    let harness = TerminalHarness::new();
    let vertices =
        |scene: Scene| -> usize { scene.meshes.iter().map(|mesh| mesh.vertices.len()).sum() };

    harness.print(&"<color=#ff0000>x</color>".repeat(250));

    let game = vertices(harness.draw());

    harness.set_line_limits(Some(LineLimits {
        text_per_line: 256,
        tags_per_line: None,
    }));

    let limited_count = vertices(harness.draw());

    assert!(limited_count < game, "{limited_count} < {game}");
    assert_eq!(harness.redraws.get(), 2);
}
