use greyhack_browser_bridge::service::{FrameCopy, FrameTable};

#[test]
fn should_store_rows_from_the_bottom_up_without_padding() {
    let frames = FrameTable::new();
    let padded_rows = [[1, 1, 1, 1, 9, 9], [2, 2, 2, 2, 9, 9]].concat();
    let mut destination = [0_u8; 8];

    frames.insert(1);
    frames.store(1, 1, 2, 6, &padded_rows);

    assert_eq!(
        frames.copy(1, &mut destination, 1, 2),
        (FrameCopy::NewFrame, 1, 2)
    );
    assert_eq!(destination, [2, 2, 2, 2, 1, 1, 1, 1]);
}

#[test]
fn should_copy_each_frame_once() {
    let frames = FrameTable::new();
    let mut destination = [0_u8; 4];

    frames.insert(1);
    frames.store(1, 1, 1, 4, &[1, 2, 3, 4]);
    frames.copy(1, &mut destination, 1, 1);

    assert_eq!(
        frames.copy(1, &mut destination, 1, 1),
        (FrameCopy::NoNewFrame, 1, 1)
    );
}

#[test]
fn should_report_the_size_when_the_destination_has_another_size() {
    let frames = FrameTable::new();
    let mut small = [0_u8; 4];
    let mut transposed = [0_u8; 16];
    let mut fitting = [0_u8; 16];

    frames.insert(1);
    frames.store(1, 4, 1, 16, &[7; 16]);

    assert_eq!(
        frames.copy(1, &mut small, 1, 1),
        (FrameCopy::SizeMismatch, 4, 1)
    );
    assert_eq!(
        frames.copy(1, &mut transposed, 1, 4),
        (FrameCopy::SizeMismatch, 4, 1)
    );
    assert_eq!(
        frames.copy(1, &mut fitting, 4, 1),
        (FrameCopy::NewFrame, 4, 1)
    );
    assert_eq!(fitting, [7; 16]);
}

#[test]
fn should_report_unknown_views() {
    let frames = FrameTable::new();

    frames.insert(1);
    frames.remove(1);

    assert_eq!(
        frames.copy(1, &mut [], 0, 0),
        (FrameCopy::UnknownView, 0, 0)
    );
    assert_eq!(
        frames.copy(2, &mut [], 0, 0),
        (FrameCopy::UnknownView, 0, 0)
    );
}

#[test]
fn should_render_nothing_before_the_first_frame() {
    let frames = FrameTable::new();

    frames.insert(1);

    assert_eq!(frames.copy(1, &mut [], 0, 0), (FrameCopy::NoNewFrame, 0, 0));
}
