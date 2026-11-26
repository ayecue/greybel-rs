use std::path::Path;

use duplex_test_support::generated::GeneratedFolder;

pub const WORKBENCH: &str = "./workbench.generated.js";

pub fn create_api_reference_web() -> GeneratedFolder {
    GeneratedFolder::create_typescript(
        Path::new(env!("GREYBEL_TS")).join("greybel-api-reference-web"),
        "greybel-api-reference",
    )
}
