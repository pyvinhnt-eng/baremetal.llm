fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let ld = format!("{manifest}/linker.ld");
    println!("cargo:rerun-if-changed={ld}");
    println!("cargo:rustc-link-arg=-T{ld}");
    println!("cargo:rustc-link-arg=--gc-sections");
}
