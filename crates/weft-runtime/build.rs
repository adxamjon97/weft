fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-check-cfg=cfg(desktop, wayland)");
    // Systems with a clipboard and file dialogs, the same list as for the dependencies.
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let os = var("CARGO_CFG_TARGET_OS");
    let unix = std::env::var_os("CARGO_CFG_UNIX").is_some();
    let phone = os != "macos" && var("CARGO_CFG_TARGET_VENDOR") == "apple" || os == "android" || os == "emscripten";
    if os == "windows" || unix && !phone {
        println!("cargo:rustc-cfg=desktop");
    }
    if unix && !phone && os != "macos" {
        println!("cargo:rustc-cfg=wayland");
    }
}
