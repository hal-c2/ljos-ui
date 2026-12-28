//! Building for another machine: its linker and C compiler, its
//! libraries, and Rust's standard library for it.

use std::path::Path;

use anyhow::bail;

use super::cargo::{self, Rust, Settings};
use super::configured::{self, Linker};

/// `triple` as a part of a variable's name, as cargo and the `cc` crate
/// write it.
fn suffix(triple: &str) -> String {
    triple.replace(['-', '.'], "_")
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
    // This machine's own linker is the one that finds its libraries.
    if triple == host {
        return Ok(());
    }
    let suffix = suffix(triple);
    let linker = format!("CARGO_TARGET_{}_LINKER", suffix.to_uppercase());
    let named = if rust.settings.get(&linker).is_some() {
        Linker::Named
    } else {
        configured::linker(rust.dir(), triple)?
    };
    if cfg!(unix) && named != Linker::Named && crate::android::on_path("zig").is_some() {
        let wrap = work.join(".zig").join(triple);
        write_zig(&wrap, triple)?;
        rust.settings.set(linker.as_str(), wrap.join("cc"));
        rust.settings.set(format!("CC_{suffix}"), wrap.join("cc"));
        rust.settings.set(format!("AR_{suffix}"), wrap.join("ar"));
    } else if named == Linker::Unnamed {
        bail!(
            "no linker for {triple}: put zig on PATH, or set {linker} (or target.{triple}.linker in cargo's settings)"
        );
    }
    Ok(())
}

/// The sysroot the text stack of a program with a window is linked from.
pub fn need_sysroot(settings: &mut Settings, triple: &str, host: &str) -> anyhow::Result<()> {
    if triple == host || !triple.contains("-linux-") {
        return Ok(());
    }
    let suffix = suffix(triple);
    let sysroot = settings.get(&format!("PKG_CONFIG_SYSROOT_DIR_{suffix}"));
    if !sysroot.is_some_and(|dir| Path::new(&dir).is_dir()) {
        bail!(
            "the text stack links fontconfig: set PKG_CONFIG_SYSROOT_DIR (and PKG_CONFIG_PATH) to a sysroot of {triple} with fontconfig's development files"
        );
    }
    settings.set(format!("PKG_CONFIG_ALLOW_CROSS_{suffix}"), "1");
    Ok(())
}

/// Said before anything is compiled, and asked of the compiler that will
/// be used: rustup knows only the ones it installed. rustc names the
/// directory for every machine it can build for, and it is there only
/// with the library in it.
fn need_standard_library(rust: &Rust<'_>, triple: &str) -> anyhow::Result<()> {
    let mut rustc = rust.rustc();
    rustc.args(["--print", "target-libdir", "--target", triple]);
    let dir = cargo::read(&mut rustc)?;
    if !Path::new(dir.trim()).is_dir() {
        bail!("Rust has no {triple} target here: run rustup target add {triple}");
    }
    Ok(())
}

/// zig's clang with its own libc for the triple: the linker, and the C
/// compiler of the C the toolkit builds (QuickJS). cc and cargo pass
/// Rust's spelling of the target, which zig does not read, so it is
/// dropped for zig's own. rustc also asks the linker for an erratum fix
/// zig's lld does not take (and needs not: it is for a core the program is
/// not tuned for), and for a musl target it names the start files Rust
/// ships, which zig's own would then be a second copy of.
fn write_zig(wrap: &Path, triple: &str) -> anyhow::Result<()> {
    std::fs::create_dir_all(wrap)?;
    for (tool, call) in [
        ("cc", format!("zig cc -target {}", zig_target(triple))),
        ("ar", "zig ar".to_owned()),
    ] {
        let script = format!(
            "#!/usr/bin/env bash\n\
             args=()\n\
             for a in \"$@\"; do case \"$a\" in --target=*|-target=*|-Wl,--fix-cortex-a53-843419|*/self-contained/*.o) ;; *) args+=(\"$a\") ;; esac; done\n\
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
    fn a_variable_has_neither_the_dashes_nor_the_dots_of_a_target() {
        assert_eq!(suffix("thumbv8m.main-none-eabi"), "thumbv8m_main_none_eabi");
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
