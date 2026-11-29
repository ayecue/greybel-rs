use greyhack_terminal_text::RgbaImage;
use greyhack_terminal_video::ImageComparison;
use jpeg_encoder::{ColorType, Encoder};

use crate::support::comparison::create_image;

#[test]
fn should_place_the_reference_left_of_the_image_at_its_height() {
    let reference = create_image(40, 20, [255, 0, 0, 255]);
    let image = create_image(100, 60, [0, 0, 255, 255]);

    let sheet = ImageComparison::new(&reference, &image).compose_side_by_side();

    assert_eq!((sheet.width, sheet.height), (120 + 8 + 100, 60));
    assert_eq!(&sheet.rgba[0..4], &[255, 0, 0, 255]);
    assert_eq!(&sheet.rgba[(sheet.rgba.len() - 4)..], &[0, 0, 255, 255]);
}

#[test]
fn should_measure_the_mean_difference_after_resampling_the_reference() {
    let reference = create_image(50, 30, [100, 100, 100, 255]);
    let same = create_image(100, 60, [100, 100, 100, 255]);
    let brighter = create_image(100, 60, [151, 151, 151, 255]);

    let unchanged = ImageComparison::new(&reference, &same).compose_difference();
    let changed = ImageComparison::new(&reference, &brighter).compose_difference();

    assert_eq!((unchanged.image.width, unchanged.image.height), (100, 60));
    assert!(unchanged.mean.abs() < f64::EPSILON);
    assert!((changed.mean - 0.2).abs() < 1e-9, "{}", changed.mean);
    assert_eq!(&changed.image.rgba[0..4], &[204, 204, 204, 255]);
}

#[test]
fn should_read_png_and_jpeg_references() {
    let folder = std::env::temp_dir().join(format!("greyhack-comparison-{}", std::process::id()));
    let image = create_image(16, 8, [200, 40, 40, 255]);
    let mut jpeg = Vec::new();

    std::fs::create_dir_all(&folder).expect("creates the folder");
    std::fs::write(folder.join("reference.png"), image.encode_png()).expect("writes the PNG");
    Encoder::new(&mut jpeg, 90)
        .encode(&image.rgba, 16, 8, ColorType::Rgba)
        .expect("encodes the JPEG");
    std::fs::write(folder.join("reference.jpg"), jpeg).expect("writes the JPEG");

    let png = ImageComparison::read_image(&folder.join("reference.png")).expect("reads the PNG");
    let jpeg: RgbaImage =
        ImageComparison::read_image(&folder.join("reference.jpg")).expect("reads the JPEG");

    std::fs::remove_dir_all(&folder).expect("removes the folder");

    assert_eq!(png, image);
    assert_eq!(
        (jpeg.width, jpeg.height, jpeg.rgba.len()),
        (16, 8, 16 * 8 * 4)
    );
    assert!(
        jpeg.rgba[0] > 150 && jpeg.rgba[1] < 90,
        "{:?}",
        &jpeg.rgba[0..4]
    );
}
