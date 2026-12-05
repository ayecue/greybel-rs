use std::path::Path;

/// A case of `Floats.tsv`, shared with the C# tests: a text of an `f64` field and the bits of its double, or
/// `number` or `range`.
pub struct FloatCase {
    pub text: String,
    pub result: String,
}

impl FloatCase {
    pub fn read_all() -> Vec<Self> {
        let path =
            Path::new(env!("TYPECAST")).join("dotnet/typecast-termbase/tests/Fixtures/Floats.tsv");
        let text = std::fs::read_to_string(path).expect("the float cases");

        text.lines()
            .filter(|line| !line.starts_with('#'))
            .map(|line| {
                let (text, result) = line.split_once('\t').expect("two columns");

                Self {
                    text: text.to_owned(),
                    result: result.to_owned(),
                }
            })
            .collect()
    }
}
