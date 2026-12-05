pub struct DeployScript;

impl DeployScript {
    /// Transpiled from `script/main.src` by greybel-deploy's tests.
    const CODE: &str = include_str!("../script/script.src");
    const TEMPORARY_FOLDER: &str = "\"$TEMPORARY_FOLDER\"";

    #[must_use]
    pub fn render(temporary_folder: &str) -> String {
        let text = format!("\"{}\"", temporary_folder.replace('"', "\"\""));

        Self::CODE.replace(Self::TEMPORARY_FOLDER, &text)
    }
}
