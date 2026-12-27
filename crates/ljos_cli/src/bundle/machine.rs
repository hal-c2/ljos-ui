//! Building for another machine: its linker and C compiler, its
//! libraries, and Rust's standard library for it.

use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::bail;

use super::cargo::{Rust, Settings};

/// `triple` as a part of a variable's name.
fn suffix(triple: &str) -> String {
    triple.replace('-', "_")
}

/// What the author set for the program's machine is that machine's alone:
/// pkg-config is also asked for this machine's libraries, by the build
/// scripts, and would answer with the other's. So each is given under the
/// target's own name.
pub fn name_pkg_config(settings: &mut Settings, triple: &str) {
    let suffix = suffix(triple);
    for name in [
        "PKG_CONFIG",
        "PKG_CONFIG_SYSROOT_DIR",
        "PKG_CONFIG_PATH",
        "PKG_CONFIG_LIBDIR",
    ] {
        let named = format!("{name}_{suffix}");
        let value = settings
            .get(&named)
            .or_else(|| settings.get(&format!("TARGET_{name}")))
            .or_else(|| settings.get(name));
        if let Some(value) = value {
            settings.set(named, value);
        }
        settings.unset(name);
    }
}

/// What `--target` sets up, where the author has not.
pub fn prepare(rust: &mut Rust<'_>, triple: &str, host: &str, work: &Path) -> anyhow::Result<()> {
    need_standard_library(rust, triple)?;
    let suffix = suffix(triple);
    let linker = format!("CARGO_TARGET_{}_LINKER", suffix.to_uppercase());
    if cfg!(unix)
        && rust.settings.get(&linker).is_none()
        && crate::android::on_path("zig").is_some()
    {
        let wrap = work.join(".zig").join(triple);
        write_zig(&wrap, triple)?;
        rust.settings.set(linker.as_str(), wrap.join("cc"));
        rust.settings.set(format!("CC_{suffix}"), wrap.join("cc"));
        rust.settings.set(format!("AR_{suffix}"), wrap.join("ar"));
    }
    if rust.settings.get(&linker).is_none() {
        bail!("no linker for {triple}: put zig on PATH, or set {linker}");
    }
    if triple.contains("-linux-") && triple != host {
        let sysroot = rust
            .settings
            .get(&format!("PKG_CONFIG_SYSROOT_DIR_{suffix}"));
        if !sysroot.is_some_and(|dir| Path::new(&dir).is_dir()) {
            bail!(
                "the text stack links fontconfig: set PKG_CONFIG_SYSROOT_DIR (and PKG_CONFIG_PATH) to a sysroot of {triple} with fontconfig's development files"
            );
        }
        rust.settings
            .set(format!("PKG_CONFIG_ALLOW_CROSS_{suffix}"), "1");
    }
    Ok(())
}

/// Said before anything is compiled. A Rust that rustup did not install
/// has no list to ask, and says so itself if it lacks one.
fn need_standard_library(rust: &Rust<'_>, triple: &str) -> anyhow::Result<()> {
    let mut rustup = Command::new("rustup");
    rustup
        .current_dir(rust.rustc().get_current_dir().unwrap_or(rust.app))
        .args(["target", "list", "--installed"])
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    let Ok(output) = rustup.output() else {
        return Ok(());
    };
    let installed = String::from_utf8_lossy(&output.stdout);
    if output.status.success() && !installed.lines().any(|line| line == triple) {
        bail!("Rust has no {triple} target here: run rustup target add {triple}");
    }
    Ok(())
}

/// zig's clang with its own libc for the triple: the linker, and the C
/// compiler of the C the toolkit builds (QuickJS). cc and cargo pass
/// Rust's spelling of the target, which zig does not read, so it is
/// dropped for zig's own. rustc also asks the linker for an erratum fix
/// zig's lld does not take (and needs not: it is for a core the program is
/// not tuned for).
fn write_zig(wrap: &Path, triple: &str) -> anyhow::Result<()> {
    std::fs::create_dir_all(wrap)?;
    for (tool, call) in [
        ("cc", format!("zig cc -target {}", zig_target(triple))),
        ("ar", "zig ar".to_owned()),
    ] {
        let script = format!(
            "#!/usr/bin/env bash\n\
             args=()\n\
             for a in \"$@\"; do case \"$a\" in --target=*|-target=*|-Wl,--fix-cortex-a53-843419) ;; *) args+=(\"$a\") ;; esac; done\n\
             exec {call} ${{args[@]+\"${{args[@]}}\"}}\n"
        );
        let file = wrap.join(tool);
        std::fs::write(&file, script)?;
        super::make_executable(&file)?;
    }
    Ok(())
}

/// glibc 2.34 is the oldest the program needs (the inspector reads
/// mallinfo2): Debian 12, Ubuntu 22.04 and later.
fn zig_target(triple: &str) -> String {
    let target = triple.replacen("-unknown", "", 1);
    if target.ends_with("-gnu") {
        format!("{target}.2.34")
    } else {
        target
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zig_spells_a_target_its_own_way() {
        assert_eq!(
            zig_target("aarch64-unknown-linux-gnu"),
            "aarch64-linux-gnu.2.34"
        );
        assert_eq!(
            zig_target("armv7-unknown-linux-musleabihf"),
            "armv7-linux-musleabihf"
        );
    }

    #[test]
    fn a_boards_pkg_config_is_the_boards_alone() {
        let mut settings = Settings::default();
        settings.set("PKG_CONFIG_PATH", "/board/plain");
        settings.set("TARGET_PKG_CONFIG_LIBDIR", "/board/target");
        settings.set("PKG_CONFIG_LIBDIR", "/board/libdir");
        settings.set("PKG_CONFIG_SYSROOT_DIR_a_b_c", "/board/named");
        settings.set("PKG_CONFIG_SYSROOT_DIR", "/board/other");
        name_pkg_config(&mut settings, "a-b-c");
        for (name, value) in [
            ("PKG_CONFIG_PATH", None),
            ("PKG_CONFIG_PATH_a_b_c", Some("/board/plain")),
            ("PKG_CONFIG_LIBDIR", None),
            ("PKG_CONFIG_LIBDIR_a_b_c", Some("/board/target")),
            ("PKG_CONFIG_SYSROOT_DIR", None),
            ("PKG_CONFIG_SYSROOT_DIR_a_b_c", Some("/board/named")),
        ] {
            assert_eq!(settings.get(name), value.map(Into::into), "{name}");
        }
    }
}
