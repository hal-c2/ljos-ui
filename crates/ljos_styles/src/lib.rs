//! Qt Quick Controls' native-look styles for Ljós, each opt-in by a cargo
//! feature: iOS, macOS, Material, Windows and FluentWinUI3
//! (docs/research/native-styles.md).
//!
//! Each enabled style is two modules: `QtQuick.Controls.<Style>`, Qt's API
//! drawn in the style (what a file written for Qt imports), and
//! `Ljos.Controls.<Name>`, `Ljos.Controls`' API drawn in it, with the
//! style's roles and sizes in its `<Name>Theme` singleton
//! (docs/DIALECT.md §4.16). The QML is compiled to IR when the crate is
//! built (`build.rs`), so a program links no parser for them
//! (ARCHITECTURE.md principle 5).
//!
//! `ljos_controls` has partial Material and macOS styles of its own, so a
//! program built without this crate still has those modules. This crate's
//! files have the same keys and are added over them, and its modules are
//! registered after them, so where it has a file, its file is the type.

use std::collections::{BTreeSet, HashMap};

use ljos_controls::style_kit::{
    self, BASIC, DRAWN, LJOS_DIRECTORY, LOOKLESS, STYLES_URL_PREFIX, StyleLibrary, TEMPLATES,
};
use ljos_engine::{Engine, LjosType, MetaRef, Version};
use ljos_platform::{ColorDialog, FileDialog, FolderDialog, FontDialog, MessageDialog};

pub mod manifest;
pub mod registration;

#[cfg(feature = "fluentwinui3")]
mod fluent;
#[cfg(feature = "ios")]
mod ios;
#[cfg(feature = "macos")]
mod macos;
#[cfg(feature = "material")]
mod material;
#[cfg(feature = "windows")]
mod windows;

pub use manifest::{STYLES, Style};

/// The enabled styles' compiled QML, as `build.rs` packs it.
///
/// An array of its own rather than a slice of `include_bytes!`, whose bytes
/// would be an anonymous constant: as a named static the pack keeps this
/// crate's name in the symbol table, so a size report
/// (`scripts/size_report.py`) charges its megabytes of `.rodata` to
/// `ljos_styles` instead of to no one.
static PACK: [u8; PACK_LEN] = *include_bytes!(concat!(env!("OUT_DIR"), "/styles.bin"));
const PACK_LEN: usize = include_bytes!(concat!(env!("OUT_DIR"), "/styles.bin")).len();

/// The enabled styles' whole pack: what a shaken build takes the files its
/// QML reaches from (`ljos::build`). Only a build script and a program
/// that is not shaken name it, so a shaken program's binary does not
/// carry it.
pub fn pack() -> &'static [u8] {
    &PACK
}

/// The names of the enabled styles, as Qt calls them (`Material`), for a
/// program that chooses a style at start among those it has.
pub fn style_names() -> impl Iterator<Item = &'static str> {
    STYLES.iter().map(|s| s.style)
}

/// Registers every enabled style's modules in `engine`: its
/// `QtQuick.Controls.<Style>` module with every name Basic has (the
/// style's own file, else the one its manifest says to borrow, else its
/// fallback style's, else Basic's), its `Ljos.Controls.<Name>` module with
/// every name `Ljos.Controls` has (its own file, else `Ljos.Controls`'
/// own, else Basic's), their `impl` modules, and its native types.
///
/// Registers the controls first if they are not yet, since the styles
/// are registered over them. Registering twice does nothing.
pub fn register(engine: &Engine) {
    ljos_controls::register(engine);
    engine.register_part(&registration::STYLES);
}

fn register_styles(engine: &Engine) {
    register_pack(engine, &PACK, false);
}

/// The styles as a shaken build registers them: only the files of the
/// pack `ljos_controls::registration::register_built` was given.
fn register_built(engine: &Engine) {
    match ljos_controls::registration::built(engine) {
        Some(built) => register_pack(engine, built.styles_pack, true),
        // Registered without what the build carries: no style files, as
        // `controls::BUILT` then has none. Not the whole pack: naming it
        // here would link it into every shaken binary.
        None => register_pack(engine, &[], true),
    }
}

/// The styles of `pack`. `built` says it is a shaken build's, which has
/// only the files its QML reaches: a control no file of which it carries
/// is then what the build left out, not a style that lacks it, and is not
/// warned of.
fn register_pack(engine: &Engine, pack: &'static [u8], built: bool) {
    let (libraries, undecoded) = StyleLibrary::from_pack(pack, STYLES_URL_PREFIX);
    let mut names: HashMap<String, Vec<String>> = HashMap::new();
    for (directory, library) in libraries {
        names.insert(directory, library.type_names());
        engine.add_component_library_over(library);
    }
    for bad in undecoded {
        style_kit::warn(engine, format!("ljos_styles: {bad}"));
    }
    // Native types first: a style's QML reads its attached type and
    // singletons, which must be in the module by the time a file loads.
    // Qt's Material and macOS ones are `ljos_controls`', which its partial
    // styles use too.
    #[cfg(feature = "material")]
    material::register(engine);
    #[cfg(feature = "ios")]
    ios::register(engine);
    #[cfg(feature = "macos")]
    macos::register(engine);
    #[cfg(feature = "windows")]
    windows::register(engine);
    #[cfg(feature = "fluentwinui3")]
    fluent::register(engine);
    // Before the styles: their files import it.
    register_shared(engine, &names);
    for style in STYLES {
        register_compat(engine, style, &names, built);
        register_dialect(engine, style, &names, built);
        register_parts(engine, style, &names);
    }
}

/// `QtQuick.Controls.<Style>`: what a file written for Qt imports.
fn register_compat(
    engine: &Engine,
    style: &Style,
    names: &HashMap<String, Vec<String>>,
    built: bool,
) {
    let uri = style.module;
    let version = Version::new(2, 15);
    for meta in LOOKLESS {
        engine.register_type(uri, version, MetaRef::Static(meta()));
    }
    let basic = style_kit::style_names(engine, BASIC);
    let own = names.get(style.directory).cloned().unwrap_or_default();
    // `ljos_controls`' partial style of the same name: what this crate
    // has no file of yet is still drawn by it.
    let partial = style_kit::style_names(engine, style.directory);
    let mut all: BTreeSet<&str> = basic.iter().map(String::as_str).collect();
    all.extend(own.iter().map(String::as_str));
    all.extend(partial.iter().map(String::as_str));
    // A control the style's page names beyond Basic's set is in the module
    // too, borrowed when there is no file of it.
    all.extend(style.controls.iter().map(|c| c.name));
    let fallback_style = format!("QtQuick/Controls/{}", style.fallback_style);
    // What the style has no file of is its fallback style's, as an import
    // of that style says: over `ljos_controls`' partial style of the same
    // name, which stands on Basic, this one stands on its fallback.
    engine.register_imports_over(
        uri,
        &[&format!("QtQuick.Controls.{}", style.fallback_style)],
    );
    for name in all {
        let drawn_here = own.iter().any(|n| n == name);
        let has_partial = partial.iter().any(|n| n == name);
        let mut from: Vec<String> = Vec::new();
        let control = style.control(name);
        // A control the docs say the style lacks is borrowed even when a
        // partial file exists, as Qt does; a file of this crate's own is
        // drawn all the same, since one is written only for a control the
        // style draws on purpose where Qt's borrows (macOS's Switch and
        // TabBar look as `Ljos.Controls.macOS`' do).
        if drawn_here
            || (has_partial && control.is_none_or(|c| c.supported || c.fallback.is_empty()))
        {
            from.push(style.directory.to_owned());
        }
        if let Some(c) = control.filter(|c| !c.fallback.is_empty()) {
            from.push(format!("QtQuick/Controls/{}", c.fallback));
        }
        from.push(fallback_style.clone());
        from.push(BASIC.to_owned());
        from.dedup();
        if !register_first(engine, uri, version, name, &from, |key, dir| {
            style_kit::remember(engine, key, dir)
        }) && !built
        {
            style_kit::warn(
                engine,
                format!("{uri}.{name}: no style has it (tried {})", from.join(", ")),
            );
        }
    }
}

/// `Ljos.Controls.<Name>`: `Ljos.Controls`' API in the style, so a file
/// moves between the styles by its import alone.
fn register_dialect(
    engine: &Engine,
    style: &'static Style,
    names: &HashMap<String, Vec<String>>,
    built: bool,
) {
    let uri = style.dialect_module;
    let version = Version::new(1, 0);
    for meta in TEMPLATES {
        engine.register_type(uri, version, MetaRef::Static(meta()));
    }
    for meta in [
        FileDialog::static_meta(),
        FolderDialog::static_meta(),
        ColorDialog::static_meta(),
        FontDialog::static_meta(),
        MessageDialog::static_meta(),
    ] {
        engine.register_type(uri, version, MetaRef::Static(meta));
    }
    ljos_controls::appearance::register_in(engine, uri);
    let own = names
        .get(style.dialect_directory)
        .cloned()
        .unwrap_or_default();
    let ljos = style_kit::style_names(engine, LJOS_DIRECTORY);
    let basic = style_kit::style_names(engine, BASIC);
    // `Theme` is among `Ljos.Controls`' names: the module has it too, so a
    // file that reads `Theme.accent` keeps working when its import moves
    // here; the style's own roles are `<Name>Theme`.
    let mut all: BTreeSet<&str> = ljos.iter().map(String::as_str).collect();
    all.extend(own.iter().map(String::as_str));
    all.extend(
        DRAWN
            .iter()
            .copied()
            .filter(|n| basic.iter().any(|b| b == n)),
    );
    for name in all {
        if own.iter().any(|n| n == name) {
            let key = format!("{}/{name}", style.dialect_directory);
            match engine.register_file_type(uri, version, &key) {
                Ok(()) => style_kit::remember_themed(engine, &key, uri, style.theme),
                Err(err) => style_kit::warn(engine, format!("{uri}.{name}: {err}")),
            }
            continue;
        }
        let from = [LJOS_DIRECTORY.to_owned(), BASIC.to_owned()];
        if !register_first(engine, uri, version, name, &from, |key, dir| {
            style_kit::remember(engine, key, dir)
        }) && !built
        {
            style_kit::warn(engine, format!("{uri}.{name}: no style has it"));
        }
    }
    if !built && !own.iter().any(|n| n == style.theme) {
        style_kit::warn(
            engine,
            format!(
                "{uri} has no {}: its controls are drawn with Ljos.Controls' roles",
                style.theme
            ),
        );
    }
}

/// `Ljos.Controls.LiquidGlass`: the glass the macOS and iOS styles draw
/// (`build.rs` packs it when either is on), a module an app may import
/// too, for glass of its own that looks as the controls' does.
fn register_shared(engine: &Engine, names: &HashMap<String, Vec<String>>) {
    let (uri, directory) = ("Ljos.Controls.LiquidGlass", "Ljos/Controls/LiquidGlass");
    for name in names.get(directory).map_or(&[][..], Vec::as_slice) {
        if let Err(err) =
            engine.register_file_type(uri, Version::new(1, 0), &format!("{directory}/{name}"))
        {
            style_kit::warn(engine, format!("{uri}.{name}: {err}"));
        }
    }
}

/// The parts a style's files share, in `<module>.impl`, for controls that
/// customise it as Qt's docs show.
fn register_parts(engine: &Engine, style: &Style, names: &HashMap<String, Vec<String>>) {
    for (uri, directory, version) in [
        (
            format!("{}.impl", style.module),
            format!("{}/impl", style.directory),
            Version::new(2, 15),
        ),
        (
            format!("{}.impl", style.dialect_module),
            format!("{}/impl", style.dialect_directory),
            Version::new(1, 0),
        ),
    ] {
        for name in names.get(&directory).map_or(&[][..], Vec::as_slice) {
            if let Err(err) =
                engine.register_file_type(&uri, version, &format!("{directory}/{name}"))
            {
                style_kit::warn(engine, format!("{uri}.{name}: {err}"));
            }
        }
    }
}

/// Registers `name` from the first directory of `from` a library has it
/// in, and tells `found` the key and directory. False when none has it.
fn register_first(
    engine: &Engine,
    uri: &str,
    version: Version,
    name: &str,
    from: &[String],
    found: impl Fn(&str, &str),
) -> bool {
    for dir in from {
        let key = format!("{dir}/{name}");
        // An error here is only "no library has it": try the next.
        if engine.register_file_type(uri, version, &key).is_ok() {
            found(&key, dir);
            return true;
        }
    }
    false
}
