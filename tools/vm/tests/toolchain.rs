use vm::request::ToolchainSelection;

#[test]
fn should_read_pnpm_from_the_package_manager() {
    let version = ToolchainSelection::parse_package_manager(
        r#"{ "name": "apps", "packageManager": "pnpm@11.5.2" }"#,
    );

    assert_eq!(version.as_deref(), Some("11.5.2"));
}

#[test]
fn should_read_a_package_version_from_a_lockfile() {
    let lock = "version = 4\n\n[[package]]\nname = \"wasm-bindgen-macro\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"wasm-bindgen\"\nversion = \"0.2.130\"\n";

    assert_eq!(
        ToolchainSelection::parse_locked_version(lock, "wasm-bindgen").as_deref(),
        Some("0.2.130")
    );
}
