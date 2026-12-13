//! Which linker rustc will run, read from what the build script is told.
//! build.rs includes this file by path, and the library's tests do too, so
//! the flag forms are tested without a build of each.

/// Whether rustc links `target` with rust-lld, its own choice on x86-64
/// Linux, given whether cargo names a linker for the target
/// (`RUSTC_LINKER`) and the target's flags as cargo passes them on
/// (`CARGO_ENCODED_RUSTFLAGS`, split on `\x1f`).
///
/// Each codegen option is read in every form rustc takes: `-C opt`,
/// `-Copt`, `--codegen opt` and `--codegen=opt`; `linker-features` also
/// under `-Z`. A later flag overrides an earlier one, as in rustc.
pub(crate) fn links_with_rust_lld(target: &str, linker_set: bool, encoded_rustflags: &str) -> bool {
    if target != "x86_64-unknown-linux-gnu" || linker_set {
        return false;
    }
    let mut lld = true;
    for (flag, option) in options(encoded_rustflags) {
        let (name, value) = option.split_once('=').unwrap_or((option, ""));
        match (flag, name) {
            // Another program links: what it runs underneath is its own.
            ('C', "linker") => lld = false,
            ('C', "linker-flavor") => lld = value.contains("lld"),
            ('C', "link-self-contained") => {
                if let Some(on) = toggle(value, "linker") {
                    lld = on;
                }
            }
            ('C' | 'Z', "linker-features") => {
                if let Some(on) = toggle(value, "lld") {
                    lld = on;
                }
            }
            ('C', "link-arg") => {
                if let Some(on) = fuse_ld(value) {
                    lld = on;
                }
            }
            ('C', "link-args") => {
                for arg in value.split_whitespace() {
                    if let Some(on) = fuse_ld(arg) {
                        lld = on;
                    }
                }
            }
            // `linker-plugin-lto` and the rest change what is linked, not
            // what links it.
            _ => {}
        }
    }
    lld
}

/// Each `-C`/`-Z` option in `encoded`, with the letter it came under.
fn options(encoded: &str) -> impl Iterator<Item = (char, &str)> {
    let mut args = encoded.split('\x1f').filter(|a| !a.is_empty());
    std::iter::from_fn(move || {
        loop {
            let arg = args.next()?;
            let flag = match arg {
                "-C" | "--codegen" => Some(('C', args.next()?)),
                "-Z" => Some(('Z', args.next()?)),
                _ => arg
                    .strip_prefix("--codegen=")
                    .map(|o| ('C', o))
                    .or_else(|| arg.strip_prefix("-C").map(|o| ('C', o)))
                    .or_else(|| arg.strip_prefix("-Z").map(|o| ('Z', o))),
            };
            if flag.is_some() {
                return flag;
            }
        }
    })
}

/// What a list such as `+linker,-sanitizers` or a plain `yes`/`no` says of
/// `component`: `None` when it says nothing.
fn toggle(value: &str, component: &str) -> Option<bool> {
    match value {
        "" | "y" | "yes" | "on" | "true" => return Some(true),
        "n" | "no" | "off" | "false" => return Some(false),
        _ => {}
    }
    value.split(',').rev().find_map(|part| {
        let (sign, name) = part.split_at_checked(1)?;
        (name == component).then_some(sign == "+")
    })
}

/// What a linker argument says of the linker under the C compiler:
/// `-fuse-ld=lld` is LLD, any other `-fuse-ld=` is not.
fn fuse_ld(arg: &str) -> Option<bool> {
    arg.strip_prefix("-fuse-ld=").map(|ld| ld == "lld")
}

#[cfg(test)]
mod tests {
    use super::links_with_rust_lld;

    const LINUX: &str = "x86_64-unknown-linux-gnu";

    fn lld(flags: &[&str]) -> bool {
        links_with_rust_lld(LINUX, false, &flags.join("\x1f"))
    }

    #[test]
    fn nothing_chosen_is_rust_lld() {
        assert!(lld(&[]));
        assert!(lld(&["-Ctarget-cpu=native", "-C", "opt-level=3"]));
    }

    #[test]
    fn only_x86_64_linux_and_no_configured_linker() {
        assert!(!links_with_rust_lld("aarch64-unknown-linux-gnu", false, ""));
        assert!(!links_with_rust_lld("x86_64-apple-darwin", false, ""));
        assert!(!links_with_rust_lld(LINUX, true, ""));
    }

    #[test]
    fn another_linker_in_any_form_is_not() {
        assert!(!lld(&["-Clinker=clang"]));
        assert!(!lld(&["-C", "linker=clang"]));
        assert!(!lld(&["--codegen", "linker=gcc"]));
        assert!(!lld(&["--codegen=linker=gcc"]));
    }

    #[test]
    fn plugin_lto_is_not_a_linker() {
        assert!(lld(&["-Clinker-plugin-lto"]));
        assert!(lld(&["-C", "linker-plugin-lto=yes"]));
    }

    #[test]
    fn self_contained_linking_decides() {
        assert!(!lld(&["-Clink-self-contained=-linker"]));
        assert!(!lld(&["-C", "link-self-contained=no"]));
        assert!(lld(&["-Clink-self-contained=+linker"]));
        assert!(lld(&["-Clink-self-contained=y"]));
        assert!(
            lld(&["-Clink-self-contained=-sanitizers"]),
            "says nothing of the linker"
        );
    }

    #[test]
    fn linker_features_decide() {
        assert!(!lld(&["-Clinker-features=-lld"]));
        assert!(!lld(&["-Z", "linker-features=-lld"]));
        assert!(lld(&["-Zlinker-features=+lld"]));
    }

    #[test]
    fn fuse_ld_names_the_linker() {
        assert!(!lld(&["-Clink-arg=-fuse-ld=mold"]));
        assert!(!lld(&["-C", "link-arg=-fuse-ld=bfd"]));
        assert!(!lld(&["-Clink-args=-Wl,-O1 -fuse-ld=gold"]));
        assert!(lld(&["-Clink-arg=-fuse-ld=lld"]));
        assert!(lld(&["-Clink-arg=-Wl,--as-needed"]));
    }

    #[test]
    fn the_last_flag_wins() {
        assert!(lld(&[
            "-Clink-arg=-fuse-ld=mold",
            "-Clink-arg=-fuse-ld=lld"
        ]));
        assert!(!lld(&[
            "-Clink-self-contained=+linker",
            "-Clinker-features=-lld"
        ]));
    }
}
