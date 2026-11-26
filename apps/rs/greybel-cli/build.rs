fn main() {
    let target = std::env::var("TARGET").expect("Cargo sets TARGET");

    println!("cargo::rustc-env=GREYBEL_TARGET={target}");
}
