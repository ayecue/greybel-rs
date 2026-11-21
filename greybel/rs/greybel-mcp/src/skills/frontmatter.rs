use std::collections::BTreeMap;

/// The frontmatter of a bundled `SKILL.md`: `name`, `description` and the `metadata` map, each on a line of its own as
/// the bundled files write them (`key: value`, metadata entries indented by two spaces).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkillFrontmatter {
    pub name: String,
    pub description: String,
    pub metadata: BTreeMap<String, String>,
}

impl SkillFrontmatter {
    /// The metadata entry that marks a skill Greybel wrote.
    pub const GENERATOR: (&str, &str) = ("generator", "greybel");

    /// The frontmatter between the leading `---` lines of `text`; empty fields when there is none.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut frontmatter = Self::default();
        let mut lines = text.lines();

        if lines.next().map(str::trim_end) != Some("---") {
            return frontmatter;
        }

        let mut in_metadata = false;

        for line in lines.take_while(|line| line.trim_end() != "---") {
            if let Some(entry) = line.strip_prefix("  ") {
                if in_metadata && let Some((key, value)) = entry.split_once(": ") {
                    frontmatter
                        .metadata
                        .insert(key.to_owned(), Self::unquote(value).to_owned());
                }

                continue;
            }

            in_metadata = line.trim_end() == "metadata:";

            match line.split_once(": ") {
                Some(("name", value)) => Self::unquote(value).clone_into(&mut frontmatter.name),
                Some(("description", value)) => {
                    Self::unquote(value).clone_into(&mut frontmatter.description);
                }
                _ => {}
            }
        }

        frontmatter
    }

    /// Whether the metadata marks the skill as written by Greybel.
    #[must_use]
    pub fn is_generated(&self) -> bool {
        let (key, value) = Self::GENERATOR;

        self.metadata
            .get(key)
            .is_some_and(|generator| generator == value)
    }

    fn unquote(value: &str) -> &str {
        let value = value.trim();

        value
            .strip_prefix('"')
            .and_then(|value| value.strip_suffix('"'))
            .unwrap_or(value)
    }
}
