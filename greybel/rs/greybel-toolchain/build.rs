//! `GREYBEL_TARGET` names the build's archive in a release.

fn main() {
    let target = std::env::var("TARGET").expect("Cargo sets TARGET");

    println!("cargo::rustc-env=GREYBEL_TARGET={target}");
}
