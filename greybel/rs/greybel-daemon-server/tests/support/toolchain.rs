use greybel_daemon_server::protocol::client::ToolchainRequest;

/// The request of `version`, or of an installed version that meets `requirement`.
pub fn request(version: &str, requirement: Option<&str>) -> ToolchainRequest {
    ToolchainRequest {
        version: version.to_owned(),
        requirement: requirement.map(str::to_owned),
    }
}
