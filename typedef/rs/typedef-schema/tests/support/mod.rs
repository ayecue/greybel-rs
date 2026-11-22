use typedef_schema::DefinitionError;

pub const SETTINGS: &str = r#"
/// Message severity.
enum Level {
    Warning,
    Error,
}

const MAX_CHARS: u32 = 160000;

tag hint: string on field, member;

/// Settings of a tool.
struct Settings {
    /// The name shown to users.
    @hint("a short name")
    name: string = "tool",
    max_chars: u32(1..=160000) = MAX_CHARS,
    level?: Level,
    tags: record<list<string>>,
}

union Output {
    Text(string),
    File { path: string, append: bool = false },
    Nothing,
}
"#;

/// Types with requirements of their own and through other types.
pub const PEOPLE: &str = r#"
struct Name { text: string(1..=8, match "[a-z]+") }
struct Person { name: Name, age: u8 }
struct Flags { on: bool }
union Owner { Person(Person), Nobody }
"#;

pub fn error_message<T: std::fmt::Debug>(result: Result<T, DefinitionError>) -> String {
    result.expect_err("the schema is invalid").to_string()
}

pub mod folders;
pub mod migration;
pub mod versions;
