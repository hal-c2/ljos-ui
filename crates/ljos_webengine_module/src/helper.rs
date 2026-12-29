//! The executable Chromium starts its renderer, GPU and utility processes
//! from, as `ljos_webengine`'s `ljos-webengine-helper` is for a program
//! that links the web engine. A set has it beside libcef, under that name.

#[cfg(all(feature = "cef", not(any(target_os = "android", target_os = "ios"))))]
fn main() {
    let _ = cef::api_hash(cef::sys::CEF_API_VERSION_LAST, 0);
    let args = cef::args::Args::new();
    let code = cef::execute_process(Some(args.as_main_args()), None, std::ptr::null_mut());
    std::process::exit(code.max(0));
}

#[cfg(not(all(feature = "cef", not(any(target_os = "android", target_os = "ios")))))]
fn main() {
    eprintln!("ljos-webengine-helper: this build has no web engine");
    std::process::exit(1);
}
