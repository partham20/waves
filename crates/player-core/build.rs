//! Links libVLC.
//!
//! Windows: set LIBVLC_LIB_DIR to the folder holding libvlc.lib (the `sdk\lib`
//! folder of VideoLAN's official vlc-3.0.x-win64 build).
//! Elsewhere: the system libvlc (e.g. `apt install libvlc-dev`).
fn main() {
    println!("cargo:rerun-if-env-changed=LIBVLC_LIB_DIR");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if let Ok(dir) = std::env::var("LIBVLC_LIB_DIR") {
        println!("cargo:rustc-link-search=native={dir}");
    }
    if target_os == "windows" {
        println!("cargo:rustc-link-lib=dylib=libvlc");
    } else {
        println!("cargo:rustc-link-lib=dylib=vlc");
    }
}
