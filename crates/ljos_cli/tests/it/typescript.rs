//! Whether `ljos check --tsc` has a TypeScript to ask, for the tests that
//! hold examples to it.

/// `LJOS_TSC`, or `deno` on the `PATH`, as the checker finds them. None
/// skips such a test, except on CI, which installs one
/// (scripts/ci-tsc-install.sh): there a skip would pass what the test is
/// there to catch, as it passed #1508's declarations.
pub fn has_typescript() -> bool {
    let found = std::env::var_os("LJOS_TSC").is_some_and(|v| !v.is_empty())
        || std::env::var_os("PATH").is_some_and(|path| {
            // As the checker finds it: `deno.exe` on Windows.
            let deno = format!("deno{}", std::env::consts::EXE_SUFFIX);
            std::env::split_paths(&path).any(|dir| dir.join(&deno).is_file())
        });
    assert!(
        found || std::env::var_os("CI").is_none(),
        "no TypeScript on CI: set LJOS_TSC (scripts/ci-tsc-install.sh) or put deno on the PATH"
    );
    found
}
