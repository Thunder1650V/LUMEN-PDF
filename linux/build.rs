use std::{env, path::PathBuf};
fn main() {
    let dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let lib = dir.join("pdfium/lib");
    assert!(
        lib.join("libpdfium.so").is_file(),
        "Run linux/fetch-pdfium.sh before building"
    );
    println!("cargo:rerun-if-changed=pdfium/lib/libpdfium.so");
    println!("cargo:rustc-link-search=native={}", lib.display());
    println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN");
}
