pub fn read_complete_png(path: &std::path::Path) -> Vec<u8> {
    let png = std::fs::read(path).expect("saved PNG");

    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "PNG signature");
    assert!(png.ends_with(b"\0\0\0\0IEND\xAE\x42\x60\x82"), "PNG IEND");
    greyhack_terminal_text::RgbaImage::decode_png(&png).expect("complete PNG");

    png
}
