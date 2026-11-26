//! The daemon reports and updates by the toolchain's version, which is greybel-cli's.

fn main() {
    let manifest = concat!(env!("CARGO_MANIFEST_DIR"), "/../greybel-cli/Cargo.toml");
    let text = std::fs::read_to_string(manifest).expect("greybel-cli's Cargo.toml is readable");
    let version = text
        .lines()
        .find_map(|line| line.strip_prefix("version = \""))
        .and_then(|tail| tail.strip_suffix('"'))
        .expect("greybel-cli's Cargo.toml has a version");

    println!("cargo:rerun-if-changed={manifest}");
    println!("cargo:rustc-env=GREYBEL_TOOLCHAIN_VERSION={version}");
}
