//! OPS-3: Windows resources for `dayflow.exe` (icon in Explorer and the
//! taskbar, version info in Properties). Nothing happens on other hosts.

fn main() {
    println!("cargo:rerun-if-changed=assets/dayflow.ico");
    #[cfg(windows)]
    windows_resources();
}

#[cfg(windows)]
fn windows_resources() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let version = env!("CARGO_PKG_VERSION");
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/dayflow.ico")
        .set("ProductName", "Dayflow")
        .set("FileDescription", "Dayflow - CalDAV calendar")
        .set("InternalName", "dayflow")
        .set("OriginalFilename", "dayflow.exe")
        .set("ProductVersion", version)
        .set("FileVersion", version)
        .set("LegalCopyright", "All rights reserved.");
    if let Err(e) = res.compile() {
        // A missing resource compiler must not break the build; CI checks the result.
        println!("cargo:warning=Windows resources not embedded: {e}");
    }
}
