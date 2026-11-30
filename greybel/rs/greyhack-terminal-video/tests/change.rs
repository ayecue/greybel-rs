use greyhack_terminal_video::FrameChange;

use crate::support::comparison::create_image;

#[test]
fn should_count_changed_pixels_and_their_rows() {
    let previous = create_image(4, 3, [10, 10, 10, 255]);
    let mut next = previous.clone();

    next.rgba[4..8].copy_from_slice(&[200, 10, 10, 255]);
    next.rgba[(4 * 4 * 2)..(4 * 4 * 2 + 4)].copy_from_slice(&[11, 12, 10, 255]);
    next.rgba[(4 * 4 * 2 + 4)..(4 * 4 * 2 + 8)].copy_from_slice(&[10, 10, 90, 255]);

    let change = FrameChange::measure(&previous, &next).expect("same size");

    assert_eq!(change.pixel_count, 2);
    assert_eq!(change.total_count, 12);
    assert_eq!(change.rows, Some((0, 2)));
    assert!(FrameChange::measure(&previous, &create_image(2, 2, [0, 0, 0, 255])).is_none());
    assert_eq!(
        FrameChange::measure(&previous, &previous).map(|change| change.rows),
        Some(None)
    );
}
