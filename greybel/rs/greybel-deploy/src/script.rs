/// The deploy script, transpiled from `script/main.src` by greybel-deploy's tests.
pub struct DeployScript;

impl DeployScript {
    const CODE: &str = include_str!("../script/script.src");
    const TEMPORARY_FOLDER: &str = "\"$TEMPORARY_FOLDER\"";

    /// The script of a session whose temporary files go below the absolute `temporary_folder`.
    #[must_use]
    pub fn render(temporary_folder: &str) -> String {
        let text = format!("\"{}\"", temporary_folder.replace('"', "\"\""));

        Self::CODE.replace(Self::TEMPORARY_FOLDER, &text)
    }
}
