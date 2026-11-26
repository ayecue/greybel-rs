const INDENT: &str = "    ";

#[derive(Debug, Default)]
pub struct CsCode {
    text: String,
    depth: usize,
}

impl CsCode {
    pub fn write_line(&mut self, line: impl AsRef<str>) {
        let line = line.as_ref();

        if !line.is_empty() {
            for _ in 0..self.depth {
                self.text.push_str(INDENT);
            }

            self.text.push_str(line);
        }

        self.text.push('\n');
    }

    pub fn write_block(&mut self, head: impl AsRef<str>, body: impl FnOnce(&mut Self)) {
        self.write_line(head);
        self.write_line("{");
        self.depth += 1;
        body(self);
        self.depth -= 1;
        self.write_line("}");
    }

    pub fn write_docs(&mut self, lines: &[String]) {
        if lines.is_empty() {
            return;
        }

        self.write_line("/// <summary>");
        for line in lines {
            let mut text = String::new();

            for char in line.chars() {
                match char {
                    '&' => text.push_str("&amp;"),
                    '<' => text.push_str("&lt;"),
                    '>' => text.push_str("&gt;"),
                    char => text.push(char),
                }
            }

            self.write_line(format!("/// {}", text.trim_end()));
        }

        self.write_line("/// </summary>");
    }

    #[must_use]
    pub fn into_text(self) -> String {
        self.text
    }
}
