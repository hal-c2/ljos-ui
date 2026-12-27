//! `ljos check --reaches`: the modules a build of a directory reaches from
//! its root, as `reaches QtQuick, QtQuick.Controls`
//! (docs/research/14-tree-shaking.md §4). `ljos bundle` builds in the
//! opt-in crates these name and no others: a module only a file nothing
//! reaches imports is not built in. Then the dependencies of the runtime
//! it needs (§5, S5), as `needs network, regex` or `needs nothing`: the
//! bundle turns on `ljos`'s features of those names, and a build that
//! does not shake needs every one. Where a file reached makes what only a
//! GPU draws (a ShaderEffect, a 3D view), `needs the GPU: Main.qml:4:5:
//! ShaderEffect`, the first place and how many more: the processor alone
//! cannot draw it (`ljos bundle --no-gpu` refuses it). Where one makes
//! a window whose colour is written to be seen through, `can be seen
//! through: Main.qml:3:1: Window`, as the first line does: the processor
//! draws it over black.
//!
//! For a build that shakes, each picture
//! whose address is computed with no extension written out, which keeps
//! every picture reader (S5b): `computed: Main.qml:4:11 may show a picture
//! of any format, so the build reads every one (write its extension out to
//! read only that one)`; `decodes its own: …` for a type that decodes
//! pictures of its own choosing, and `from the network: …` for a picture
//! whose address on the network names no format. Then what the build carries of the
//! controls' styles (§6.4): `style: Basic` and the style files its QML
//! reaches, or `carries every style` for a build that does not shake.
//! Then, for a build that shakes, each part of the toolkit it links that
//! not every program has, with the types and parts outside it that asked
//! for it: `links controls::DESIGN for Ljos.Design.Motion`, or, where one
//! type brings in a large part, `links controls::CONTROLS for
//! QtQuick.Controls.Button alone, of its 90 types`.
//! Then what it leaves out of the files beside its QML (§7, S6): `leaves
//! out img/old.png, fonts/title.ttf`, `leaves out no files`, or `carries
//! every file` for a build that does not shake. When it leaves any out,
//! each path computed with nothing of it written out, which names nothing
//! the build can see: `computed: Main.qml:4:27 may name a file the build
//! leaves out (--keep keeps it)`. Then what it leaves out of the files it
//! carries (§7, S7): `drops Main.qml Old, logic.lts cube, unread.lts (not
//! run)`, each inline component nothing reaches, export nothing reads and
//! module nothing reads anything of, `drops no components or exports`, or
//! `keeps every component and export` for a build that does not shake.
//! Then what it carries of the catalogues in the directory's `i18n` (§7,
//! S8): `carries catalogues de (12 of 40 messages)`, `leaves out
//! catalogues fr` for a locale `--locale` did not name, or `carries no
//! catalogues`. Last, with `--subset-font`, what it does to those fonts:
//! `subsets fonts/icons.ttf (14 of 2234 glyphs)`, `keeps fonts/emoji.ttf
//! whole (it has colour glyphs)`, `subsets no fonts`, or `keeps every
//! font whole` for a build that does not shake. Then whether its program
//! needs the JS engine (features/tooling/no-js-engine.feature): `runs
//! without the JS engine` when the compiler lowered all of every file it
//! carries or the build writes the rest as Rust, else `needs the JS engine:
//! Main.qml:4:11: binding`, the first place a program without it refuses
//! (and how many more), or why it cannot tell. With `--update-key` no Rust
//! counts for the directory's own files, as an update brings none.
//! With `--kept FILE` it writes what the program would keep there, as the
//! build's `kept.json`, for `ljos update --for` (§7, S9): compiled against
//! the toolkit's modules as the build compiles, linking what the QML needs
//! and what `--with` names, and with `--sources` carrying its sources.
//! It records the program without the JS engine when the line above says
//! it runs without it, as the bundle builds it, unless `--sources`,
//! `--with user-qml` or `--with js` keeps the engine: an update that needs
//! it is then refused (features/tooling/no-js-engine.feature).

use std::collections::BTreeSet;

use anyhow::{Context as _, bail};
use ljos::build::reach::DynamicKind;
use ljos::build::{
    Carried, CarriedFiles, EngineOracle, Gpu, JsEngine, Need, Options, SeeThrough, Shake,
};
use ljos_engine::ComponentSource as _;
use ljos_ir::ImportSource;

use super::Check;

pub fn report(check: &Check, say: &mut dyn FnMut(String)) -> anyhow::Result<()> {
    macro_rules! say_line {
        ($($words:tt)*) => { say(format!($($words)*)) };
    }
    let [dir] = check.dirs.as_slice() else {
        bail!("--reaches takes one directory, the program's");
    };
    if !dir.is_dir() {
        bail!("{} is not a directory", dir.display());
    }
    let shake = check
        .shake
        .as_deref()
        .map_or(Some(Shake::Types), Shake::parse)
        .context("--shake takes none, modules or types")?;
    let mut options = Options::new()
        .without_sources()
        .with_root(check.root.as_str())
        .with_shake(shake);
    for pattern in &check.keep {
        options = options.keeping(pattern.as_str());
    }
    for style in &check.keep_style {
        options = options.keeping_style(style.as_str());
    }
    if !check.locale.is_empty() {
        options = options.with_locales(check.locale.iter().map(String::as_str));
    }
    for pattern in &check.subset_font {
        options = options.subsetting_font(pattern.as_str());
    }
    // As the build compiles it: for the style it chooses, which reads the
    // program's own `qtquickcontrols2.conf` too.
    let source = options
        .compile_source(&[dir.as_path()])
        .with_context(|| format!("{} does not compile", dir.display()))?;
    let reach = options.reach(&source, &[dir.as_path()], &ljos_front::QtTypeOracle);
    // The modules whose types are reached, and those the files reached
    // import: an import whose types the pass does not see named (a
    // module read only from a script) is still the program's to build in.
    let mut modules: BTreeSet<String> = reach.modules.keys().cloned().collect();
    for key in source.keys() {
        let Some(file) = source.load(key) else {
            continue;
        };
        if !reach.files.contains(&file.dialect.file_name(key)) {
            continue;
        }
        for import in &file.imports {
            if let ImportSource::Module(uri) = &import.source
                && !import.in_project
            {
                modules.insert(uri.clone());
            }
        }
    }
    let modules: Vec<String> = modules.into_iter().collect();
    say_line!("reaches {}", modules.join(", "));
    let needs: Vec<&str> = options
        .needs(&reach)
        .into_iter()
        .map(|need| need.feature())
        .collect();
    if needs.is_empty() {
        say_line!("needs nothing");
    } else {
        say_line!("needs {}", needs.join(", "));
    }
    let gpu = Gpu::of(&reach);
    if !gpu.places().is_empty() {
        say_line!("{gpu}");
    }
    if let Some(windows) = SeeThrough::of(&reach) {
        say_line!("{windows}");
    }
    // Each place that made the build read every picture format, so the
    // author can write the one it shows out.
    if options.shake() != Shake::None {
        for dynamic in &reach.dynamic {
            if !matches!(
                dynamic.kind,
                DynamicKind::Picture | DynamicKind::PictureType | DynamicKind::NetworkPicture
            ) {
                continue;
            }
            // A script module's is placed by its file alone.
            let place = if dynamic.line == 0 {
                dynamic.file.clone()
            } else {
                format!("{}:{}:{}", dynamic.file, dynamic.line, dynamic.column)
            };
            if dynamic.kind == DynamicKind::Picture {
                say_line!(
                    "computed: {place} may show a picture of any format, so the build reads every one (write its extension out to read only that one)"
                );
            } else if dynamic.kind == DynamicKind::NetworkPicture {
                // The server says what it sends: an address that names
                // a format is the author's to write, when it has one.
                say_line!(
                    "from the network: {place} may show a picture of any format, so the build reads every one"
                );
            } else {
                // No address names what it decodes, so there is nothing
                // the author could write out.
                say_line!(
                    "decodes its own: {place} may decode a picture of any format, so the build reads every one"
                );
            }
        }
    }
    // Against every module a build has, as `ljos::build` follows the
    // style files: the style is the one the bundle's build script
    // chooses, from this process's variables and the program's own
    // `qtquickcontrols2.conf`.
    let engine = ljos::engine();
    let oracle = EngineOracle::from_engine(&engine);
    let carried = options.carried(&[dir.as_path()], &engine, &reach, &oracle);
    say_line!("{}", carried.style_line());
    // A build that carries every style has said so once.
    if carried != Carried::Every {
        say_line!("{}", carried.files_line());
    }
    for link in options.links(&engine, &reach, &oracle) {
        say_line!("{link}");
    }
    let files = options
        .carried_files(&[dir.as_path()], &reach)
        .with_context(|| format!("cannot read the files under {}", dir.display()))?;
    say_line!("{}", files.line());
    // One whose written parts bound it keeps what they bound; one with
    // nothing written out is kept only by `--keep`, so the author is
    // told where it is.
    if matches!(&files, CarriedFiles::Reached { left_out, .. } if !left_out.is_empty()) {
        for dynamic in &reach.dynamic {
            if dynamic.kind == DynamicKind::Asset && dynamic.keep.iter().all(|keep| keep == "*") {
                say_line!(
                    "computed: {}:{}:{} may name a file the build leaves out (--keep keeps it)",
                    dynamic.file,
                    dynamic.line,
                    dynamic.column
                );
            }
        }
    }
    say_line!("{}", options.dead_code(&source, &reach).line());
    let catalogues = options
        .catalogues(&[dir.as_path()], &reach)
        .with_context(|| format!("cannot read the catalogues under {}", dir.display()))?;
    say_line!("{}", catalogues.line());
    if !check.subset_font.is_empty() {
        if options.shake() == Shake::None {
            // What a user's edit writes may be in any script.
            say_line!("keeps every font whole");
        } else {
            let fonts = options
                .fonts(&[dir.as_path()], &reach)
                .with_context(|| format!("cannot read the fonts under {}", dir.display()))?;
            say_line!("{}", fonts.line());
        }
    }
    // Against the engine, as the program's build and `ljos update`
    // compile: a file's tiers, which say whether its program needs the JS
    // engine, are the engine's types', and a kept set read from Qt's table
    // alone keys the toolkit's own types under other modules, and refuses
    // updates the program takes. The report above stays on the table, and
    // has said the compiler's diagnostics.
    let dirs = [dir.as_path()];
    let options = if check.kept.is_some() && check.sources {
        options.with_sources()
    } else {
        options
    };
    let source = options
        .compile_against_quietly(&dirs, &engine)
        .with_context(|| format!("{} does not compile", dir.display()))?;
    let reach = options.reach(&source, &dirs, &oracle);
    let options = match &check.update_key {
        Some(key) => options.with_update_key(&crate::update::public_key(key)?)?,
        None => options,
    };
    let js = options.js_engine(&source, &engine, &reach, &oracle);
    say_line!("{}", js.line());
    if let Some(kept) = &check.kept {
        // What the bundle turns on: what the QML needs and what `--with`
        // names. Recorded, or the kept set takes an update needing any
        // dependency, which the program then refuses.
        let mut linked = options.needs(&reach);
        linked.extend(
            check
                .with
                .iter()
                .map(String::as_str)
                .filter_map(Need::from_feature),
        );
        // As the bundle decides: without the JS engine when nothing it
        // carries needs it, unless its users change it (it carries its
        // sources, or `--with user-qml`: a user's edit may need it) or
        // `--with js` keeps it, as the bundle's `--js`.
        let options = options.linking(linked);
        let options = if js == JsEngine::Without
            && !check.sources
            && !check
                .with
                .iter()
                .any(|part| part == "js" || part == "user-qml")
        {
            options.without_js()
        } else {
            options
        };
        let installed = options.installed(&engine, &reach, &oracle);
        std::fs::write(kept, installed.to_json())
            .with_context(|| format!("cannot write {}", kept.display()))?;
    }
    Ok(())
}
