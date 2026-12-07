//! Compiles the enabled styles' QML (`qml/`) to IR and packs it into one
//! file that `src/lib.rs` embeds, as `ljos_controls/build.rs` does for the
//! built-in styles, so the crate ships no QML text and never links the
//! compiler (ARCHITECTURE.md principle 5). And turns what the docs say of
//! each enabled style (`manifests/*.toml`) into tables (`manifest.rs`).
//!
//! Only the enabled styles are compiled: a program carries only the looks
//! it may show, and a style a lead has not finished cannot fail a build
//! that does not ask for it. The enabled directories are copied under
//! `OUT_DIR/qml` and that copy is compiled, so the keys are the same as
//! they would be from `qml/` (`QtQuick/Controls/Material/Button`), which
//! are `ljos_controls`' own keys for its partial Material and macOS: the
//! files here replace those (`src/lib.rs`).
//!
//! The types the compiler reads the QML against are `ljos_controls`': Qt's
//! table where one was generated on this machine, else Ljós's committed
//! one, with the same tolerance while that is being written again
//! (`LJOS_OWN_TYPES=write`, see `ljos_controls/build.rs`).

use std::{
    env,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

use ljos_style_manifest::{Behaviour, Manifest};

/// Set to `write` while Ljós's table of its own types is being written.
const WRITE: &str = "LJOS_OWN_TYPES";

const STALE: &str = ". This build reads QML against crates/qt_types/src/ljos.txt: if a native \
                     member was added since that was written, write it again with \
                     `LJOS_OWN_TYPES=write cargo test -p ljos_cli --test it -- own_types::`";

/// One style this crate can carry.
struct Def {
    /// The cargo feature, as `CARGO_FEATURE_<FEATURE>` spells it.
    feature: &'static str,
    /// Qt's name, as `QtQuick.Controls.<style>` and a manifest's `style`.
    style: &'static str,
    /// The name of its dialect module, `Ljos.Controls.<dialect>`.
    dialect: &'static str,
    /// Its theme singleton in that module. Not always `<dialect>Theme`: a
    /// QML type name starts with a capital, so iOS's is `IOSTheme` and
    /// macOS's `MacOSTheme`.
    theme: &'static str,
}

/// The styles, by the names docs/research/native-styles.md gives them.
/// FluentWinUI3's dialect module is `Ljos.Controls.Fluent`: the WinUI
/// version is Qt's detail, not part of what the look is called.
const DEFS: &[Def] = &[
    Def {
        feature: "MATERIAL",
        style: "Material",
        dialect: "Material",
        theme: "MaterialTheme",
    },
    Def {
        feature: "MACOS",
        style: "macOS",
        dialect: "macOS",
        theme: "MacOSTheme",
    },
    Def {
        feature: "IOS",
        style: "iOS",
        dialect: "iOS",
        theme: "IOSTheme",
    },
    Def {
        feature: "WINDOWS",
        style: "Windows",
        dialect: "Windows",
        theme: "WindowsTheme",
    },
    Def {
        feature: "FLUENTWINUI3",
        style: "FluentWinUI3",
        dialect: "Fluent",
        theme: "FluentTheme",
    },
];

/// Modules several styles' files share, each copied when any of the
/// features beside it is on. Liquid Glass is drawn the same by macOS and
/// iOS, compat and dialect, and an iOS-only build cannot reach macOS's
/// `impl` (ljos_shell turns on only its platform's style), so its parts
/// have a directory of their own.
const SHARED: &[(&str, &[&str])] = &[("Ljos/Controls/LiquidGlass", &["MACOS", "IOS"])];

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets it"));
    let qml = root.join("qml");
    let manifests = root.join("manifests");
    println!("cargo:rerun-if-changed=build.rs");
    rerun_if_changed(&qml);
    rerun_if_changed(&manifests);

    let enabled: Vec<&Def> = DEFS
        .iter()
        .filter(|d| env::var_os(format!("CARGO_FEATURE_{}", d.feature)).is_some())
        .collect();

    let files = compile(&qml, &out_dir.join("qml"), &enabled);
    fs::write(out_dir.join("styles.bin"), pack(&files)).expect("OUT_DIR is writable");

    let manifests = read_manifests(&manifests);
    let source = manifest_source(&enabled, &manifests);
    fs::write(out_dir.join("manifest.rs"), source).expect("OUT_DIR is writable");
}

/// Copies the enabled styles' directories under `stage` and compiles
/// them; nothing enabled is an empty pack.
fn compile(qml: &Path, stage: &Path, enabled: &[&Def]) -> Vec<(String, Vec<u8>)> {
    // A style turned off since the last build must not stay in the copy.
    if stage.exists() {
        fs::remove_dir_all(stage).expect("OUT_DIR is writable");
    }
    fs::create_dir_all(stage).expect("OUT_DIR is writable");
    let mut any = false;
    for def in enabled {
        for dir in [
            format!("QtQuick/Controls/{}", def.style),
            format!("Ljos/Controls/{}", def.dialect),
        ] {
            let from = qml.join(&dir);
            if from.is_dir() {
                copy_dir(&from, &stage.join(&dir));
                any = true;
            } else {
                println!(
                    "cargo:warning=ljos_styles: {} is enabled but has no {dir} yet",
                    def.style
                );
            }
        }
    }
    if !any {
        return Vec::new();
    }
    for (dir, features) in SHARED {
        if enabled.iter().any(|d| features.contains(&d.feature)) {
            copy_dir(&qml.join(dir), &stage.join(dir));
        }
    }

    let results = ljos_compiler::compile_project(stage)
        .unwrap_or_else(|e| panic!("{}: {e}", stage.display()));
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut failed = false;
    for r in results {
        let name = r.name();
        match r.result {
            Ok(c) => {
                for (module, d) in c.all_diagnostics() {
                    let (_, _, message) = ljos_compiler::text_error(module, d);
                    println!(
                        "cargo:warning={name}: {}: {message}",
                        severity_text(d.severity)
                    );
                }
                failed |= c.has_errors();
                let bytes = c
                    .file
                    .to_bytes()
                    .unwrap_or_else(|e| panic!("{}: {e}", r.key));
                files.push((r.key, bytes));
            }
            Err(ds) => {
                for d in ds {
                    println!(
                        "cargo:warning={name}: {}: {}",
                        severity_text(d.severity),
                        d.message
                    );
                }
                failed = true;
            }
        }
    }
    if failed {
        let own_table = !qt_types::has_qt_table();
        let writing = own_table && env::var_os(WRITE).is_some_and(|value| value == "write");
        assert!(
            writing,
            "the enabled styles do not compile (see the warnings){}",
            if own_table { STALE } else { "" }
        );
        println!("cargo:rerun-if-env-changed={WRITE}");
        println!(
            "cargo:warning=ljos_styles: the enabled styles do not compile against Ljós's table \
             of types as committed, which is being written again: this build has none of them. \
             Run the same command once more."
        );
        files.clear();
    }
    files.sort();
    files
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("OUT_DIR is writable");
    let entries = fs::read_dir(from).unwrap_or_else(|e| panic!("{}: {e}", from.display()));
    for e in entries.flatten() {
        let p = e.path();
        let target = to.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &target);
        } else {
            fs::copy(&p, &target).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        }
    }
}

/// Count, then per file: key length, key, IR length, IR. Lengths are
/// little-endian `u32`s, as `ljos_controls::style_kit::StyleLibrary`
/// reads them.
fn pack(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let len = |n: usize| {
        u32::try_from(n)
            .expect("a style file under 4 GiB")
            .to_le_bytes()
    };
    let mut out = Vec::new();
    out.extend_from_slice(&len(files.len()));
    for (key, bytes) in files {
        out.extend_from_slice(&len(key.len()));
        out.extend_from_slice(key.as_bytes());
        out.extend_from_slice(&len(bytes.len()));
        out.extend_from_slice(bytes);
    }
    out
}

/// Every manifest, valid or not: one that does not read fails the build,
/// as a misspelt hand field would otherwise vanish.
fn read_manifests(dir: &Path) -> Vec<Manifest> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|p| ljos_style_manifest::read(p).unwrap_or_else(|e| panic!("{e}")))
        .collect()
}

/// `manifest.rs`: `STYLES`, one `Style` per enabled style, in the types
/// `src/manifest.rs` declares. A style with no manifest yet still has its
/// modules, with empty tables.
fn manifest_source(enabled: &[&Def], manifests: &[Manifest]) -> String {
    let mut s = String::from("// Written by build.rs from manifests/*.toml.\n\n");
    s.push_str("pub static STYLES: &[Style] = &[\n");
    for def in enabled {
        let m = manifests.iter().find(|m| m.style == def.style);
        if m.is_none() {
            println!(
                "cargo:warning=ljos_styles: {} is enabled but manifests/ has no manifest of it",
                def.style
            );
        }
        let empty = Manifest::default();
        let m = m.unwrap_or(&empty);
        let module = format!("QtQuick.Controls.{}", def.style);
        let dialect_module = format!("Ljos.Controls.{}", def.dialect);
        for (field, stated, ours) in [
            ("module", &m.module, &module),
            ("dialect_module", &m.dialect_module, &dialect_module),
        ] {
            if !stated.is_empty() && stated != ours {
                println!(
                    "cargo:warning=ljos_styles: the {} manifest's {field} is {stated:?}, \
                     but this crate registers {ours:?}",
                    def.style
                );
            }
        }
        let fallback_style = if m.fallback_style.is_empty() {
            "Basic"
        } else {
            &m.fallback_style
        };
        let _ = writeln!(s, "    Style {{");
        let _ = writeln!(s, "        style: {:?},", def.style);
        let _ = writeln!(s, "        module: {module:?},");
        let _ = writeln!(s, "        dialect_module: {dialect_module:?},");
        let _ = writeln!(
            s,
            "        directory: {:?},",
            format!("QtQuick/Controls/{}", def.style)
        );
        let _ = writeln!(
            s,
            "        dialect_directory: {:?},",
            format!("Ljos/Controls/{}", def.dialect)
        );
        let _ = writeln!(s, "        theme: {:?},", def.theme);
        let _ = writeln!(s, "        qt_version: {:?},", m.qt_version);
        let _ = writeln!(s, "        platforms: &{:?},", m.platforms);
        let _ = writeln!(s, "        default_on: &{:?},", m.default_on);
        let _ = writeln!(s, "        fallback_style: {fallback_style:?},");

        s.push_str("        controls: &[\n");
        for c in &m.controls {
            let _ = writeln!(
                s,
                "            Control {{ name: {:?}, supported: {}, fallback: {:?} }},",
                c.name, c.supported, c.fallback
            );
        }
        s.push_str("        ],\n");

        s.push_str("        attached: &[\n");
        for a in &m.attached {
            let _ = writeln!(s, "            Attached {{");
            let _ = writeln!(s, "                name: {:?},", a.name);
            s.push_str("                properties: &[\n");
            for p in &a.properties {
                let hand = p.behaviour == Behaviour::Hand;
                let default = if hand {
                    "DataDefault::None".to_owned()
                } else {
                    data_default(&p.r#type, &p.default, m)
                };
                let _ = writeln!(
                    s,
                    "                    Property {{ name: {:?}, ty: {:?}, default_text: {:?}, \
                     default: {default}, inherits: {}, readonly: {}, since: {:?}, hand: {hand} }},",
                    p.name, p.r#type, p.default, p.inherits, p.readonly, p.since
                );
            }
            s.push_str("                ],\n");
            s.push_str("                methods: &[\n");
            for meth in &a.methods {
                let _ = writeln!(
                    s,
                    "                    Method {{ name: {:?}, signature: {:?} }},",
                    meth.name, meth.signature
                );
            }
            s.push_str("                ],\n");
            let _ = writeln!(s, "            }},");
        }
        s.push_str("        ],\n");

        s.push_str("        enums: &[\n");
        for e in &m.enums {
            let _ = writeln!(
                s,
                "            Enum {{ owner: {:?}, name: {:?}, values: &{:?} }},",
                e.owner, e.name, e.values
            );
        }
        s.push_str("        ],\n");

        s.push_str("        environment: &[\n");
        for e in &m.environment {
            let _ = writeln!(
                s,
                "            Environment {{ name: {:?}, values: {:?} }},",
                e.name, e.values
            );
        }
        s.push_str("        ],\n");

        s.push_str("        conf: &[\n");
        for c in &m.conf {
            let _ = writeln!(
                s,
                "            Conf {{ group: {:?}, key: {:?}, values: {:?} }},",
                c.group, c.key, c.values
            );
        }
        s.push_str("        ],\n");
        let _ = writeln!(s, "    }},");
    }
    s.push_str("];\n");
    s
}

/// The default the docs state, as a value the table holds, written as
/// Rust. What it cannot read as the property's type is kept as text, and
/// an unstated default is `None`: the native type's own default then.
fn data_default(ty: &str, text: &str, m: &Manifest) -> String {
    let text = text.trim();
    if text.is_empty() {
        return "DataDefault::None".into();
    }
    if let Some((owner, value)) = text.split_once('.') {
        // `Material.Pink`: a value of one of the style's enumerations.
        if let Some((e, index)) = m.enums.iter().find_map(|e| {
            (e.owner == owner)
                .then(|| e.values.iter().position(|v| v == value).map(|i| (e, i)))
                .flatten()
        }) {
            return format!(
                "DataDefault::Enum {{ owner: {:?}, name: {:?}, value: {value:?}, index: {index} }}",
                e.owner, e.name
            );
        }
    }
    match ty {
        "bool" => match text {
            "true" => return "DataDefault::Bool(true)".into(),
            "false" => return "DataDefault::Bool(false)".into(),
            _ => {}
        },
        "int" | "real" | "double" | "number" => {
            if let Ok(n) = text.parse::<f64>()
                && n.is_finite()
            {
                return format!("DataDefault::Number({n:?})");
            }
        }
        "color" => {
            if let Some(argb) = color(text) {
                return format!("DataDefault::Color(0x{argb:08x})");
            }
        }
        _ => {}
    }
    let unquoted = text
        .strip_prefix('"')
        .and_then(|t| t.strip_suffix('"'))
        .unwrap_or(text);
    format!("DataDefault::Text({unquoted:?})")
}

/// `#rgb`, `#rrggbb` or `#aarrggbb`, as QML writes a colour, to ARGB.
fn color(text: &str) -> Option<u32> {
    let hex = text.strip_prefix('#')?;
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        3 => {
            let (r, g, b) = ((v >> 8) & 0xf, (v >> 4) & 0xf, v & 0xf);
            Some(0xff00_0000 | ((r * 0x11) << 16) | ((g * 0x11) << 8) | (b * 0x11))
        }
        6 => Some(0xff00_0000 | v),
        8 => Some(v),
        _ => None,
    }
}

/// Cargo's log has one line per diagnostic, so each says whether it is
/// the kind that makes the build panic.
fn severity_text(severity: ljos_compiler::Severity) -> &'static str {
    match severity {
        ljos_compiler::Severity::Error => "error",
        ljos_compiler::Severity::Warning => "warning",
        ljos_compiler::Severity::Hint => "hint",
    }
}

fn rerun_if_changed(dir: &Path) {
    println!("cargo:rerun-if-changed={}", dir.display());
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            rerun_if_changed(&p);
        } else {
            println!("cargo:rerun-if-changed={}", p.display());
        }
    }
}
