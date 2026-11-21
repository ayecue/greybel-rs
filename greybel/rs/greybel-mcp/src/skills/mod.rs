//! The Agent Skills bundled with the server: how to use its tools for a task. The server offers them through the MCP
//! Skills extension, and `greybel skill install` writes them into an agent's skills folder.

mod frontmatter;
mod install;
mod library;
mod mcp;

pub use frontmatter::SkillFrontmatter;
pub use install::{SkillInstallError, SkillInstallation};
pub use library::{BundledFile, BundledSkill, SkillLibrary};
