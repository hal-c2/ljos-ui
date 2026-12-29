//! Where the library finds the runtime (`lib/`, one above its own
//! `lib/ljos/`) and libcef (`lib/cef/`), and the helper, which lies beside
//! libcef, finds that and the standard library. DT_RPATH, as the
//! program's (examples/packed-app/build.rs says why).

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux") {
        println!("cargo::rustc-link-arg=-Wl,-rpath,$ORIGIN/..:$ORIGIN/../cef");
        println!("cargo::rustc-link-arg=-Wl,--disable-new-dtags");
    }
}
