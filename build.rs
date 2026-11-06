//! Puts the icon of the executable into the binary (Windows only).
//!
//! The icon of a macOS application comes from the bundle, so nothing is done
//! there. On Windows the icon of the file has to be inside the executable.

fn main() {
    println!("cargo:rerun-if-changed=src/icon/windows/CatHead-color.ico");
    // The build script runs on the machine that builds, so the icon is only
    // embedded when the build happens on Windows.
    #[cfg(target_os = "windows")]
    embed_icon();
}

/// Puts the icon of the CatHead into the executable.
#[cfg(target_os = "windows")]
fn embed_icon() {
    let mut resource = winres::WindowsResource::new();
    resource.set_icon("src/icon/windows/CatHead-color.ico");
    resource
        .compile()
        .expect("无法把图标嵌进 Windows 可执行文件");
}
