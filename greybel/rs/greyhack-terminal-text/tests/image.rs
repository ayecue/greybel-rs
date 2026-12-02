use std::fmt::Write as _;

use greybel_terminal_extension::{Area, CanvasLayer, Command, DockSide};
use greyhack_terminal_text::{TerminalImage, TerminalView};
use greyhack_text_mesh_assets::TERMINAL_THEME;

use crate::support::image::{CaptureSet, TOLERANCE};

#[test]
fn should_draw_the_terminal_the_way_text_mesh_pro_does() {
    let captures = CaptureSet::read();
    let mut report = String::new();
    let mut worst = 1.0_f64;

    for case in &captures.cases {
        let share = captures.matching_share(case);

        let _ = writeln!(report, "{share:.4} {}", case.source);

        worst = worst.min(share);
    }

    eprintln!("{report}");
    assert!(
        worst >= 0.995,
        "share of pixels within {TOLERANCE}/255 per case:\n{report}"
    );
}

#[test]
fn should_draw_text_outside_the_docked_region() {
    for side in [DockSide::Top, DockSide::Bottom] {
        let mut layer = CanvasLayer::default();

        for command in [
            Command::Palette {
                colors: vec![0x0000_0000],
            },
            Command::Canvas {
                canvas: 1,
                area: Area {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 10,
                },
                scale: 4 * Command::SCALE_UNIT,
            },
            Command::Frame {
                canvas: 1,
                pixels: vec![0; 10],
            },
            Command::Present { canvas: 1 },
            Command::Dock { side },
        ] {
            layer.apply(&command).expect("a drawing command");
        }

        let mut view = TerminalView::new(200.0, 100.0);

        view.set_text("first\nsecond");

        let image = TerminalImage::draw_with_scene(&view, 1.0, &layer.scene());
        let region = layer.scene().region_for(200.0, 100.0);
        let background = TERMINAL_THEME.background;

        assert_eq!(region.height, 40.0);

        let rows = if side == DockSide::Top {
            0..40
        } else {
            60..100
        };

        for y in rows {
            for x in 0..200 {
                let offset = (y * 200 + x) * 4;

                assert_eq!(
                    &image.rgba[offset..offset + 4],
                    &[background.r, background.g, background.b, background.a],
                    "text entered the {side:?} region at {x},{y}"
                );
            }
        }

        let text_pixels = image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| **pixel != [background.r, background.g, background.b, background.a])
            .count();

        assert!(text_pixels > 0);
    }
}
