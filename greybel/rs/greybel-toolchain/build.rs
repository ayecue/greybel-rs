//! Sets `GREYBEL_TARGET` to the Rust target this crate is built for, which names a release's archive.

fn main() {
    let target = std::env::var("TARGET").expect("Cargo sets TARGET");

    println!("cargo::rustc-env=GREYBEL_TARGET={target}");
}
