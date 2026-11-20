/// The scripting guide of the API reference (`greybel/ts/greybel-api-reference-web/guide`), its chapters in
/// `guide.json`'s order.
pub struct GuideBook {
    pub chapters: &'static [Chapter],
}

/// A chapter: its file name without `.md` as the id, its title and Markdown.
pub struct Chapter {
    pub id: &'static str,
    pub markdown: &'static str,
}

/// A part of a chapter under one heading.
pub struct Section<'a> {
    pub chapter: &'a Chapter,
    pub heading: &'a str,
    pub markdown: &'a str,
}

macro_rules! chapter {
    ($id:literal, $file:literal) => {
        Chapter::new(
            $id,
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../ts/greybel-api-reference-web/guide/",
                $file
            )),
        )
    };
}

impl GuideBook {
    const CHAPTERS: &[Chapter] = &[
        chapter!("introduction", "introductions/greyscript.md"),
        chapter!("syntax", "chapters/syntax.md"),
        chapter!("values", "chapters/values.md"),
        chapter!("type-conversion", "chapters/type-conversion.md"),
        chapter!("operators", "chapters/operators.md"),
        chapter!("variables", "chapters/variables.md"),
        chapter!("control-flow", "chapters/control-flow.md"),
        chapter!("functions", "chapters/functions.md"),
        chapter!("classes", "chapters/classes.md"),
        chapter!("errors", "chapters/errors.md"),
        chapter!("greybel", "chapters/greybel.md"),
        chapter!("syntax-features", "chapters/syntax-features.md"),
        chapter!(
            "documentation-comments",
            "chapters/documentation-comments.md"
        ),
        chapter!("greyscript", "chapters/greyscript.md"),
        chapter!("exploits", "chapters/exploits.md"),
        chapter!("tools", "chapters/tools.md"),
    ];

    pub const fn new() -> Self {
        Self {
            chapters: Self::CHAPTERS,
        }
    }

    /// The chapter with `id` or title `name`, ignoring case.
    pub fn chapter(&self, name: &str) -> Option<&Chapter> {
        self.chapters.iter().find(|chapter| {
            chapter.id.eq_ignore_ascii_case(name) || chapter.title().eq_ignore_ascii_case(name)
        })
    }

    pub fn sections(&self) -> impl Iterator<Item = Section<'_>> {
        self.chapters.iter().flat_map(Chapter::sections)
    }
}

impl Chapter {
    const fn new(id: &'static str, markdown: &'static str) -> Self {
        Self { id, markdown }
    }

    /// The text of the first heading, or the id.
    pub fn title(&self) -> &str {
        self.sections()
            .into_iter()
            .find(|section| section.heading != self.id)
            .map_or(self.id, |section| section.heading)
    }

    /// The chapter split at its headings outside code blocks, heading text without `#`; text before the first
    /// heading has the chapter's id as its heading.
    pub fn sections(&self) -> Vec<Section<'_>> {
        let mut sections = Vec::new();
        let mut is_code = false;
        let mut start = 0;
        let mut heading = self.id;
        let mut offset = 0;

        for line in self.markdown.split_inclusive('\n') {
            if line.trim_start().starts_with("```") {
                is_code = !is_code;
            } else if !is_code && line.starts_with('#') {
                if offset > start {
                    sections.push(Section {
                        chapter: self,
                        heading,
                        markdown: &self.markdown[start..offset],
                    });
                }

                start = offset;
                heading = line.trim_start_matches('#').trim();
            }

            offset += line.len();
        }

        sections.push(Section {
            chapter: self,
            heading,
            markdown: &self.markdown[start..],
        });

        sections
    }
}
