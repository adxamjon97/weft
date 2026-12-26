fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-check-cfg=cfg(desktop, wayland, browser, reader)");
    // Systems with a clipboard and file dialogs, the same list as for the dependencies.
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let os = var("CARGO_CFG_TARGET_OS");
    let unix = std::env::var_os("CARGO_CFG_UNIX").is_some();
    let phone = os != "macos" && var("CARGO_CFG_TARGET_VENDOR") == "apple" || os == "android" || os == "emscripten";
    if os == "windows" || unix && !phone {
        println!("cargo:rustc-cfg=desktop");
        if std::env::var_os("CARGO_FEATURE_ACCESSIBILITY").is_some() {
            println!("cargo:rustc-cfg=reader");
        }
    }
    // A page in a browser: no threads, no files, and the window is a canvas.
    if var("CARGO_CFG_TARGET_ARCH") == "wasm32" && os == "unknown" {
        println!("cargo:rustc-cfg=browser");
    }
    if unix && !phone && os != "macos" {
        println!("cargo:rustc-cfg=wayland");
    }
}
