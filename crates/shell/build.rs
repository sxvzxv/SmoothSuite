//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    // Windows Server runners can lack Security Center and Wireless LAN.
    // Both probes check availability before calling the imported functions.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-lib=delayimp");
        for dll in ["wscapi.dll", "wlanapi.dll"] {
            println!("cargo:rustc-link-arg=/DELAYLOAD:{dll}");
        }
    }
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/smooth.ico")
        .set_manifest_file("res/smooth.manifest")
        .set("ProductName", "SmoothSuite")
        .set("FileDescription", "SmoothSuite")
        .set("CompanyName", "Smooth contributors")
        .set("OriginalFilename", "SmoothSuite.exe")
        .set("InternalName", "SmoothSuite")
        .set("LegalCopyright", "Smooth contributors, GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
