//! Where the module finds the runtime: in `lib/`, one above its own
//! `lib/ljos/`. The runtime is loaded already when the module is opened,
//! and the dynamic linker matches it by name, so this is what a tool that
//! reads the library alone (`ldd`) follows. DT_RPATH, as the program's,
//! so the standard library the runtime needs is found there too.

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN/..");
        println!("cargo:rustc-link-arg=-Wl,--disable-new-dtags");
    }
}
