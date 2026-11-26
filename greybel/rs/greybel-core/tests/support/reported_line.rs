use greybel_core::{Dialect, ParserOptions, parse};

pub fn parse_reported_line(source: &str) -> u32 {
    let options = ParserOptions {
        strict_mode: true,
        ..ParserOptions::new(Dialect::GreyScript)
    };

    parse(source, options)
        .unwrap_err()
        .reported_line
        .expect("a reported line")
}
