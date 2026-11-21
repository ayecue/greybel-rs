use rmcp::model::{
    ReadResourceResult, Resource, ResourceContents, Skill, SkillFrontmatter, SkillResource,
    SkillResources,
};

use super::{BundledSkill, SkillLibrary};

impl SkillLibrary {
    const MARKDOWN: &str = "text/markdown";

    /// Every bundled skill as the MCP Skills extension lists it, with each file's digest and size.
    #[must_use]
    pub fn mcp_skills() -> Vec<Skill> {
        Self::SKILLS.iter().map(Self::mcp_skill).collect()
    }

    /// The `SKILL.md` of every bundled skill, for `resources/list`.
    #[must_use]
    pub fn manifest_resources() -> Vec<Resource> {
        Self::SKILLS
            .iter()
            .map(|skill| {
                let frontmatter = skill.frontmatter();
                let manifest = skill.manifest();

                Resource::new(skill.uri(manifest.path), frontmatter.name)
                    .with_description(frontmatter.description)
                    .with_mime_type(Self::MARKDOWN)
                    .with_size(manifest.text.len() as u64)
            })
            .collect()
    }

    /// The file at `uri` for `resources/read`; `None` when no bundled skill has it.
    #[must_use]
    pub fn read(uri: &str) -> Option<ReadResourceResult> {
        let (_, file) = Self::file_at(uri)?;

        Some(ReadResourceResult::new(vec![
            ResourceContents::text(file.text, uri).with_mime_type(Self::MARKDOWN),
        ]))
    }

    fn mcp_skill(skill: &BundledSkill) -> Skill {
        let frontmatter_text = skill.frontmatter();
        let mut frontmatter =
            SkillFrontmatter::new(frontmatter_text.name, frontmatter_text.description);

        if !frontmatter_text.metadata.is_empty() {
            frontmatter =
                frontmatter.with_field("metadata", serde_json::json!(frontmatter_text.metadata));
        }

        let mut files: Vec<SkillResource> = skill
            .files
            .iter()
            .map(|file| SkillResource::from_bytes(skill.uri(file.path), file.text.as_bytes()))
            .collect();

        files.sort_by(|a, b| a.uri.cmp(&b.uri));

        Skill::new(
            skill.uri(BundledSkill::MANIFEST),
            frontmatter,
            SkillResources::Files(files),
        )
    }
}
