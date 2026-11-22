//! Test support of the typedef generators: the fixtures of `typedef/fixtures` and the code a generator writes from
//! them into a typedef-core test folder, which that language's tests compile and run.

use std::path::{Path, PathBuf};

/// A schema of `typedef/fixtures` and the file a generator writes from it.
pub struct GeneratedFixture {
    source: PathBuf,
    output: PathBuf,
    variable: &'static str,
    package: &'static str,
}

impl GeneratedFixture {
    /// The fixture `name`.schema, generated into `output` below the typedef folder by `package`'s tests, which
    /// rewrite it when the environment variable `variable` is set.
    #[must_use]
    pub fn new(name: &str, output: &str, variable: &'static str, package: &'static str) -> Self {
        let typedef = Path::new(env!("TYPEDEF"));

        Self {
            source: typedef.join("fixtures").join(format!("{name}.schema")),
            output: typedef.join(output),
            variable,
            package,
        }
    }

    /// The fixture `name`.schema, generated into `output` outside the typedef folder.
    #[must_use]
    pub fn with_path(
        name: &str,
        output: PathBuf,
        variable: &'static str,
        package: &'static str,
    ) -> Self {
        Self {
            output,
            ..Self::new(name, "", variable, package)
        }
    }

    /// The source of the fixture `name`.schema, such as a schema another fixture is generated with.
    #[must_use]
    pub fn read_fixture(name: &str) -> String {
        std::fs::read_to_string(
            Path::new(env!("TYPEDEF"))
                .join("fixtures")
                .join(format!("{name}.schema")),
        )
        .expect("the fixture is read")
    }

    #[must_use]
    pub fn read_source(&self) -> String {
        std::fs::read_to_string(&self.source).expect("the fixture is read")
    }

    /// Rewrites the generated file with `contents` when the update variable is set, then asserts that it has them.
    pub fn assert_up_to_date(&self, contents: &str) {
        if std::env::var_os(self.variable).is_some() {
            std::fs::write(&self.output, contents).expect("the generated file is written");
        }

        let current = std::fs::read_to_string(&self.output).unwrap_or_default();

        assert!(
            current == contents,
            "{} is out of date; run `{}=1 cargo nextest run -p {}`",
            self.output.display(),
            self.variable,
            self.package
        );
    }
}
