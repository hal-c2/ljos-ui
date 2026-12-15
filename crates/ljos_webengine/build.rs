//! Which backend shows pages on the target, and where the helper finds
//! libcef.
//!
//! A feature says what the application asks for; the target says what
//! there is. `cef` is Chromium beside the program, which only a desktop
//! has; `system` is the system's own web view, which only Android has.
//! The cfgs the code reads are what is both asked for and there:
//! `web_cef` and `web_system`.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(web_cef)");
    println!("cargo::rustc-check-cfg=cfg(web_system)");
    let cef = std::env::var_os("CARGO_FEATURE_CEF").is_some();
    let system = std::env::var_os("CARGO_FEATURE_SYSTEM").is_some();
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let phone = os == "android" || os == "ios";
    if cef && !phone {
        println!("cargo::rustc-cfg=web_cef");
    }
    if system && os == "android" {
        println!("cargo::rustc-cfg=web_system");
    }
    if cef && os == "linux" {
        println!("cargo::rustc-link-arg-bins=-Wl,-rpath,$ORIGIN");
    }
}
