//! The software-drawn terminal against Unity's captures of the same lines with Grey Hack's setup.

use std::fmt::Write as _;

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
