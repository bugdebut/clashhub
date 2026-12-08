//! Puts the icon and the application manifest into the executable (Windows only).
//!
//! The icon of a macOS application comes from the bundle, so nothing is done
//! there. On Windows the icon of the file has to be inside the executable.
//!
//! The manifest is the one the interface engine asks the host for (ADR 0041):
//! without it Windows loads the old common controls, and the program stops
//! before it starts with 「无法定位程序输入点 TaskDialogIndirect」. The
//! default engine embeds a manifest of its own, so this one must go when the
//! engine is switched back.

fn main() {
    println!("cargo:rerun-if-changed=src/icon/windows/CatHead-color.ico");
    println!("cargo:rerun-if-changed=src/icon/windows/app.manifest.xml");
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
    resource.set_manifest_file("src/icon/windows/app.manifest.xml");

    resource
        .compile()
        .expect("无法把图标嵌进 Windows 可执行文件");
}
