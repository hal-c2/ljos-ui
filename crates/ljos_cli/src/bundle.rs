//! `ljos bundle`: a directory of QML built into one small program of its
//! own, or, with `--dylib`, into a program and the shared runtime it
//! loads. It works in any directory, with `ljos` and Rust installed and no
//! checkout of the toolkit (docs/research/17-size-tiers.md §6); `mise run
//! bundle` runs it on a checkout, so there is one bundler.
//!
//! The order of the work: which tier and which Ljós ([`ljos::build::tier`],
//! [`toolkit`]); what the QML reaches, asked of `ljos check --reaches` in
//! this process ([`reach`]); the features and cargo's words for it
//! ([`plan`]), and what draws the program ([`painters`]); then cargo
//! ([`cargo`], and [`machine`] for another machine; what cargo's own
//! settings say of it, [`configured`]), and what it built copied, weighed
//! ([`report`]) or laid out as a set ([`set`]). A program for a panel has
//! none of the choices in the middle: [`panel`] makes it.

use std::ffi::OsString;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use anyhow::{Context as _, bail};
use clap::Args;
use ljos_compiler::tier::Tier;

use crate::check::Check;
use crate::stdout::outln;
use crate::update::Update;

mod cargo;
mod chromium;
mod configured;
mod kept;
mod machine;
mod painters;
mod panel;
pub(crate) mod plan;
mod reach;
mod report;
mod set;
mod toolkit;

use cargo::{Rust, Settings};
use painters::{Painters, WindowPart};
use plan::{Module, quote};
use reach::Report;
use toolkit::{Toolkit, Tree};

#[derive(Args)]
pub struct Bundle {
    /// The application's directory.
    #[arg(default_value = ".")]
    dir: PathBuf,
    /// The root component, a file of the directory without .ljos or .qml.
    #[arg(long, default_value = "Main", value_name = "NAME")]
    root: String,
    /// What the program is for (default: the tier the application's
    /// Cargo.toml names, or app). panel is a program for a Linux screen
    /// with no window system: no window, no JS engine, and only what a
    /// device draws; the options for a window are refused.
    #[arg(long, value_parser = crate::tier::parser(), value_name = "TIER")]
    tier: Option<Tier>,
    /// The window's title for a root that does not set one (default: the
    /// root's name).
    #[arg(long, value_name = "TITLE")]
    title: Option<String>,
    /// Build for another machine (aarch64-unknown-linux-gnu, say): needs
    /// Rust's standard library for it, a linker (zig on PATH will do) and,
    /// on Linux, a sysroot with fontconfig's development files
    /// (`PKG_CONFIG_SYSROOT_DIR`), which a program of tier panel does not
    /// ask for. Without it the program is for the machine cargo builds for
    /// (`CARGO_BUILD_TARGET`, or `build.target` of its settings): such a
    /// build brings its own linker and pkg-config settings.
    #[arg(long, value_name = "TRIPLE")]
    target: Option<String>,
    /// With QtQuick3D's views, which wgpu draws.
    #[arg(long = "3d")]
    three_d: bool,
    /// Leave out GL as well as wgpu: the processor alone draws the program
    /// (Linux), which needs less memory and draws large animated areas
    /// more slowly. QML that only a GPU draws (a `ShaderEffect`, a 3D view)
    /// is refused, its line named, and a window that can be seen through
    /// is warned of: it is drawn over black. Without it a program for
    /// Linux draws with GL, and where GL cannot be had with the processor
    /// (with wgpu when its QML has 3D views, when its users change it, or
    /// with --with wgpu).
    #[arg(long)]
    no_gpu: bool,
    /// Leave out X11 (Linux): the program opens its windows on Wayland
    /// alone, and on a desktop with X11 alone it says why it does not
    /// start.
    #[arg(long)]
    no_x11: bool,
    /// Leave out the title bar the program draws itself where the Wayland
    /// compositor draws none (Linux; GNOME's): a window has a plain frame
    /// there, which moves, resizes and closes it and shows no title.
    #[arg(long)]
    no_title_bar: bool,
    /// Leave the JavaScript engine out whatever the QML needs: a file that
    /// needs it is refused when it loads. Without --no-js or --js, a
    /// static program is built without it when nothing it carries needs it:
    /// its bindings and scripts are lowered by the compiler, or built into
    /// it as Rust.
    #[arg(long)]
    no_js: bool,
    /// Keep the JavaScript engine even when nothing the program carries
    /// needs it: for a program that will be given QML it does not carry
    /// yet.
    #[arg(long)]
    js: bool,
    /// With the MCP inspector `ljos observe` attaches to
    /// (`LJOS_MCP=inspect` turns it on); links the compiler.
    #[arg(long)]
    inspector: bool,
    /// What else to build in, comma-separated: optional parts (collation,
    /// woff, monospace, user-qml), wgpu to draw with it where GL cannot be
    /// had (Linux; about 2 MB), the dependencies a value computed while the
    /// program runs may need (network, regex, markdown, worker, svg, jpeg,
    /// webp, gif, tiff) and opt-in modules the QML does not reach
    /// (folderlistmodel, localstorage, xml, jsonmodel, lottie, media, pdf,
    /// physics, timeline, positioning, webrtc, and with --dylib webengine; pdf too
    /// for an Image of a PDF document).
    #[arg(long, value_delimiter = ',', value_name = "PARTS")]
    with: Vec<String>,
    /// How much of the toolkit the program keeps: the parts that register
    /// the types its QML reaches, every type of each module it reaches, or
    /// everything. --inspector and user-qml keep everything whatever this
    /// says.
    #[arg(long, default_value = "types", value_name = "types|modules|none")]
    shake: String,
    /// A file (pages/*.qml, img/*.png) or type (QtQuick.Canvas) to keep
    /// whatever reaches it, * standing for anything: what a computed
    /// address names. May be given again.
    #[arg(long, value_name = "PATTERN")]
    keep: Vec<String>,
    /// Carry every file of this style (Universal) besides the one the QML
    /// was compiled for (`QT_QUICK_CONTROLS_STYLE`). May be given again.
    #[arg(long, value_name = "STYLE")]
    keep_style: Vec<String>,
    /// Also list the style files the build carries.
    #[arg(long)]
    list_styles: bool,
    /// Also list the files beside the QML the build leaves out.
    #[arg(long)]
    list_files: bool,
    /// Also list the components and exports the build drops.
    #[arg(long)]
    list_code: bool,
    /// Also list the parts of the toolkit the build links and what asked
    /// for each.
    #[arg(long)]
    list_parts: bool,
    /// Carry the catalogue (i18n/*.po, *.ts, *.ljl) of this locale (de,
    /// pt_BR) and leave out the others'; without it every language's is
    /// carried. May be given again.
    #[arg(long, value_name = "LOCALE")]
    locale: Vec<String>,
    /// Cut this font (fonts/icons.ttf, fonts/*.ttf) to the characters the
    /// QML and its catalogues write out; one whose glyphs are drawn other
    /// than by character is kept whole. May be given again.
    #[arg(long, value_name = "PATTERN")]
    subset_font: Vec<String>,
    /// Drop the files' /// descriptions from the pack, as a shaken build
    /// does unless told --keep-docs; the inspector keeps them.
    #[arg(long, overrides_with = "keep_docs")]
    strip_docs: bool,
    /// Carry the files' /// descriptions in a shaken build too.
    #[arg(long, overrides_with = "strip_docs")]
    keep_docs: bool,
    /// Link the toolkit from the shared runtime and lay out a set: the
    /// program in <out>/bin, the runtime and Rust's standard library in
    /// <out>/lib, and each module that is a library of its own in
    /// <out>/lib/ljos, loaded when a file first imports it. Linux only;
    /// needs readelf or objdump, and strip.
    #[arg(long)]
    dylib: bool,
    /// Cargo's profile (default: small, for size; trial builds a program to
    /// try: a third larger, and built in seconds once the toolkit is
    /// compiled for it; with --dylib, dylib, which is release without LTO).
    #[arg(long, value_name = "NAME")]
    profile: Option<String>,
    /// Where the program goes (default: target/bundle/<the directory's
    /// name> in the directory; with --dylib, the set's directory, default
    /// target/bundle/sets/<the directory's name>).
    #[arg(long, value_name = "FILE")]
    out: Option<PathBuf>,
    /// Say what the program weighs: its stripped size, its size under gzip
    /// -9, its sections and its symbols by crate, also written as
    /// <out>.size.json; with --dylib, for each file of the set. ELF
    /// programs only; needs python3, and nm and strip.
    #[arg(long)]
    report: bool,
    /// Make an update of the directory's QML for this installed program (a
    /// program this command built, or the kept.json its build wrote)
    /// instead of a program, as `ljos update` does; the program's own build
    /// options are used, so --shake, --keep and the like are not given.
    /// Exits with 2 when the program would refuse the update.
    #[arg(long, value_name = "PROGRAM")]
    update_for: Option<PathBuf>,
    /// The program takes only updates signed with this key: the public key
    /// file `ljos update --new-key` wrote (app.key.pub) or its 64 hex
    /// digits. An update brings no Rust, so such a program keeps the
    /// JavaScript engine unless the compiler lowered every file of the
    /// directory's own (--js and --no-js decide otherwise).
    #[arg(long, value_name = "KEY")]
    update_key: Option<String>,
    /// With --update-for: sign the update with this key file of `ljos
    /// update --new-key`.
    #[arg(long, value_name = "KEYFILE")]
    sign: Option<PathBuf>,
    /// The Ljós the program is built with: a checkout of it, or a revision
    /// of its repository (40 hex digits), which cargo fetches. Default: the
    /// one this ljos was built from.
    #[arg(long, value_name = "DIR|REVISION")]
    toolkit: Option<String>,
    /// Say what the QML reaches and what would be built, and build
    /// nothing. The commands it prints are for bash.
    #[arg(long)]
    dry: bool,
}

/// What the summary lists rather than counts.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lists {
    pub styles: bool,
    pub files: bool,
    pub code: bool,
    pub parts: bool,
}

/// `path`, whole and without links: what is said of it names one place,
/// whatever directory it is read from.
pub fn whole(path: &Path) -> anyhow::Result<PathBuf> {
    let path =
        std::fs::canonicalize(path).with_context(|| format!("cannot find {}", path.display()))?;
    // Windows writes a canonical path as `\\?\C:\…`, which rustc's and
    // cargo's own tools do not all read.
    #[cfg(windows)]
    if let Some(plain) = path.to_str().and_then(|text| text.strip_prefix(r"\\?\"))
        && !plain.starts_with("UNC\\")
    {
        return Ok(plain.into());
    }
    Ok(path)
}

/// Lets a file be run; on Windows its name does.
fn make_executable(file: &Path) -> anyhow::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755))
            .with_context(|| format!("cannot make {} a program", file.display()))?;
    }
    #[cfg(not(unix))]
    let _ = file;
    Ok(())
}

fn size_of(file: &Path) -> anyhow::Result<u64> {
    Ok(std::fs::metadata(file)
        .with_context(|| format!("cannot read {}", file.display()))?
        .len())
}

/// The program, as the command line and what the QML reaches make it.
struct Program<'a> {
    asked: &'a Bundle,
    app: &'a Path,
    /// The application's name: its directory's.
    name: &'a str,
    profile: &'a str,
    out: &'a Path,
    /// Where the bundler keeps what it makes on the way.
    work: &'a Path,
    /// The machine named by `--target`, `CARGO_BUILD_TARGET` or cargo's
    /// settings.
    built_for: Option<&'a str>,
    features: Vec<String>,
    modules: Vec<&'static Module>,
    without_js: bool,
    painters: Painters,
    /// The variables packed-app's build script reads.
    variables: Vec<(&'static str, OsString)>,
    settings: Settings,
}

/// What a tier's program is planned as, before anything is fetched.
#[allow(clippy::large_enum_variant)]
enum Planned<'a> {
    App(Program<'a>),
    Panel(panel::Program<'a>),
}

impl Bundle {
    /// 0, or 2 for an update the program would refuse.
    pub fn run(mut self) -> anyhow::Result<u8> {
        if self.js && self.no_js {
            bail!("--js keeps the JS engine and --no-js leaves it out: one or the other");
        }
        if !["types", "modules", "none"].contains(&self.shake.as_str()) {
            bail!("--shake is types, modules or none, not {}", self.shake);
        }
        if !self.dir.is_dir() {
            bail!("{} is not a directory", self.dir.display());
        }
        let app = whole(&self.dir)?;
        let name = app
            .file_name()
            .map_or_else(|| "app".into(), |name| name.to_string_lossy().into_owned());
        let work = match std::env::var_os("LJOS_BUNDLE_DIR").filter(|dir| !dir.is_empty()) {
            // Whole, as cargo and the linker read it from elsewhere.
            Some(dir) => std::path::absolute(&dir)
                .with_context(|| format!("cannot tell where {} is", dir.display()))?,
            None => app.join("target").join("bundle"),
        };
        let tier = match self.tier {
            Some(tier) => tier,
            None => ljos::build::tier::of_project(&app)?,
        };
        // Before an update is packed, which such a program does not take.
        if tier == Tier::Panel {
            panel::refuse(&self)?;
        }
        if let Some(program) = &self.update_for {
            return self.update(&app, program, &work.join(format!("{name}.update")));
        }
        if self.sign.is_some() {
            bail!("--sign signs an update: give it with --update-for");
        }
        if !["ljos", "qml"]
            .iter()
            .any(|kind| app.join(format!("{}.{kind}", self.root)).is_file())
        {
            bail!(
                "{} has no {root}.ljos or {root}.qml (name the root with --root)",
                app.display(),
                root = self.root
            );
        }
        if !matches!(tier, Tier::App | Tier::Panel) {
            bail!(
                "{} is an application of tier {tier}, which `ljos bundle` does not build yet: it builds app and panel",
                app.display(),
            );
        }
        let toolkit = Toolkit::find(self.toolkit.as_deref())?;
        let cargo_runs_in = toolkit.built_in(&app);
        configured::refuse_forced(cargo_runs_in)?;
        if self.target.as_deref() == Some(configured::HOST) {
            self.target = Some(configured::host(cargo_runs_in)?);
        }
        let built_for = match &self.target {
            Some(triple) => Some(triple.clone()),
            None => configured::machine(cargo_runs_in)?,
        };
        let machine = built_for.as_deref().unwrap_or(std::env::consts::OS);
        self.check_machine(machine)?;
        if tier == Tier::Panel {
            panel::check_machine(machine)?;
        } else {
            self.drawing(machine, false)
                .check(self.three_d, &self.parts())?;
        }
        let update_key = self.update_key.as_deref().map(public_key).transpose()?;
        let out = match &self.out {
            Some(out) => std::path::absolute(out)
                .with_context(|| format!("cannot tell where {} is", out.display()))?,
            // Not beside the static program, whose name is its own.
            None if self.dylib => work.join("sets").join(&name),
            None => {
                let windows = built_for
                    .as_deref()
                    .map_or(cfg!(windows), |triple| triple.contains("-windows"));
                work.join(if windows {
                    format!("{name}.exe")
                } else {
                    name.clone()
                })
            }
        };

        outln!("tier {tier}");
        outln!("{}", toolkit.line());
        if out.strip_prefix(&app).is_ok_and(|below| {
            !below
                .iter()
                .any(|part| ljos_compiler::skipped_dir(&part.to_string_lossy()))
        }) {
            outln!(
                "{} is among the application's own files, which each build reads: a place under target/ is not",
                out.display()
            );
        }

        let built_for = built_for.as_deref();
        let program = if tier == Tier::Panel {
            Planned::Panel(panel::Program::of(
                &self, &app, &name, &work, &out, built_for,
            )?)
        } else {
            Planned::App(self.plan(&app, &name, &work, &out, built_for, update_key)?)
        };
        // A dry run fetches nothing, so of a revision that is not here it
        // says the words without the place.
        let elsewhere = matches!(toolkit, Toolkit::Revision { .. });
        let tree = if self.dry && elsewhere {
            None
        } else {
            Some(toolkit.fetch(&work, &app)?)
        };
        if self.dry {
            match program {
                Planned::App(program) => program.say(tree.as_ref())?,
                Planned::Panel(program) => program.say(tree.as_ref()),
            }
        } else {
            let tree = tree.context("no toolkit to build with")?;
            match program {
                Planned::App(program) => program.build(&tree)?,
                Planned::Panel(program) => program.build(&tree)?,
            }
        }
        Ok(0)
    }

    /// An update for an installed program, which `ljos update` makes.
    fn update(&self, app: &Path, program: &Path, default_out: &Path) -> anyhow::Result<u8> {
        if self.update_key.is_some() {
            bail!(
                "--update-key builds a program that takes signed updates; an update is signed with --sign"
            );
        }
        for file in std::iter::once(program).chain(self.sign.as_deref()) {
            if !file.is_file() {
                bail!("{} is not a file", file.display());
            }
        }
        let out = if self.dry {
            None
        } else {
            let out = self.out.as_deref().unwrap_or(default_out);
            make_parent(out)?;
            Some(out.to_owned())
        };
        Update::of(app.to_owned(), program.to_owned(), out, self.sign.clone()).run()
    }

    /// What this command makes for no such machine yet, said before the
    /// QML is read.
    fn check_machine(&self, machine: &str) -> anyhow::Result<()> {
        if self.dylib {
            // Only Linux's layout exists so far: Android's APK, macOS's
            // @rpath bundles and Windows's DLL search are steps D9 and D10
            // of docs/research/15-runtime-modules.md.
            if machine.contains("-android") {
                bail!(
                    "--dylib lays out a Linux set; Android's is step D10 of docs/research/15-runtime-modules.md, not {machine}'s"
                );
            }
            if !machine.contains("-linux-") && machine != "linux" {
                bail!(
                    "--dylib lays out a Linux set; macOS's and Windows's are step D9 of docs/research/15-runtime-modules.md, not {machine}'s"
                );
            }
        }
        if self.report
            && (machine.contains("-apple-")
                || machine.contains("-windows-")
                || matches!(machine, "macos" | "windows"))
        {
            bail!("--report reads ELF programs (Linux, Android), not {machine}'s");
        }
        Ok(())
    }

    /// Reads what the QML reaches, says it, and settles what is built.
    fn plan<'a>(
        &'a self,
        app: &'a Path,
        name: &'a str,
        work: &'a Path,
        out: &'a Path,
        built_for: Option<&'a str>,
        update_key: Option<String>,
    ) -> anyhow::Result<Program<'a>> {
        let mut asked: Vec<String> = Vec::new();
        if self.three_d {
            asked.push("quick3d".into());
        }
        if self.inspector {
            asked.push("inspector".into());
        }
        asked.extend(self.parts());
        if self.dylib {
            asked.push("dylib".into());
        }
        // `--with inspector` builds the same program as `--inspector`, so
        // it keeps what that keeps.
        let inspector = asked.iter().any(|part| part == "inspector");
        let malleable = inspector || asked.iter().any(|part| part == "user-qml");
        // What the inspector is asked to make, and a user's file, may name
        // anything (ARCHITECTURE.md goal 1).
        let shake = if malleable {
            "none"
        } else {
            self.shake.as_str()
        };
        if malleable {
            outln!(
                "malleable: keeps every standard module; opt-in modules (localstorage, xml, …) only when imported or named with --with"
            );
        } else if shake == "none" {
            outln!("keeps every module (--shake none)");
        }
        if inspector && self.strip_docs {
            outln!("malleable: keeps its descriptions (--strip-docs is not for the inspector)");
        }
        let docs = if inspector || self.keep_docs {
            "keep"
        } else if self.strip_docs {
            "strip"
        } else {
            ""
        };

        let report = self.reach(app, shake, &asked, update_key.as_deref())?;
        for line in report.summary(Lists {
            styles: self.list_styles,
            files: self.list_files,
            code: self.list_code,
            parts: self.list_parts,
        }) {
            outln!("{line}");
        }
        outln!(
            "{} descriptions",
            if docs == "keep" || docs.is_empty() && shake == "none" {
                "keeps"
            } else {
                "drops"
            }
        );
        let without_js = self.leaves_js_out(&report, malleable);
        let mut features = plan::features(&asked, &report, malleable);
        let machine = built_for.unwrap_or(std::env::consts::OS);
        let painters = self
            .drawing(machine, malleable)
            .settle(&report, &mut features)?;
        for line in &painters.said {
            outln!("{line}");
        }
        let modules = if self.dylib {
            plan::add_needed(&mut features);
            plan::modules(&features)
        } else {
            if features.iter().any(|part| part == "webengine") {
                bail!(
                    "{name} shows web pages, which takes Chromium: a library, and files it reads as it runs. A program of one file cannot carry them; build a set with --dylib (Linux)"
                );
            }
            Vec::new()
        };

        let mut variables = vec![
            ("LJOS_APP_DIR", app.as_os_str().to_owned()),
            ("LJOS_APP_ROOT", self.root.clone().into()),
            (
                "LJOS_APP_TITLE",
                self.title.as_ref().unwrap_or(&self.root).into(),
            ),
            ("LJOS_APP_SHAKE", shake.into()),
            ("LJOS_APP_KEEP", self.keep.join("\n").into()),
            ("LJOS_APP_KEEP_STYLE", self.keep_style.join("\n").into()),
            ("LJOS_APP_DOCS", docs.into()),
            ("LJOS_APP_LOCALES", self.locale.join("\n").into()),
            ("LJOS_APP_SUBSET_FONTS", self.subset_font.join("\n").into()),
        ];
        // Said even when there is none, as the author's shell may name one.
        variables.push(("LJOS_APP_UPDATE_KEY", update_key.unwrap_or_default().into()));

        let profile = self
            .profile
            .as_deref()
            .unwrap_or(if self.dylib { "dylib" } else { "small" });
        let mut settings = Settings::default();
        if self.dylib {
            // Rust's standard library is linked dynamically too, as the
            // runtime does it: a program has one of it.
            let (variable, separator) = flags_variable();
            let flags = format!("-C{separator}prefer-dynamic");
            let flags = match std::env::var(variable).ok().filter(|set| !set.is_empty()) {
                Some(set) => format!("{set}{separator}{flags}"),
                None => flags,
            };
            settings.set(variable, flags);
        }
        if self.report {
            // The report reads the symbols, and strips the program itself.
            settings.set(plan::profile_variable(profile, "STRIP"), "false");
        }
        Ok(Program {
            asked: self,
            app,
            name,
            profile,
            out,
            work,
            built_for,
            features,
            modules,
            without_js,
            painters,
            variables,
            settings,
        })
    }

    /// The parts `--with` names.
    fn parts(&self) -> Vec<String> {
        self.with
            .iter()
            .map(|part| part.trim().to_owned())
            .filter(|part| !part.is_empty())
            .collect()
    }

    fn drawing<'a>(&self, machine: &'a str, malleable: bool) -> painters::Asked<'a> {
        painters::Asked {
            no_gpu: self.no_gpu,
            without: match (self.no_x11, self.no_title_bar) {
                (false, false) => &[],
                (true, false) => &[WindowPart::X11],
                (false, true) => &[WindowPart::TitleBar],
                (true, true) => &[WindowPart::X11, WindowPart::TitleBar],
            },
            malleable,
            set: self.dylib,
            machine,
        }
    }

    /// What the QML reaches, as `ljos check --reaches` prints it.
    fn reach(
        &self,
        app: &Path,
        shake: &str,
        asked: &[String],
        update_key: Option<&str>,
    ) -> anyhow::Result<Report> {
        let mut words = vec![
            "--reaches".to_owned(),
            format!("--root={}", self.root),
            format!("--shake={shake}"),
        ];
        let mut keep = |pattern: &str| words.push(format!("--keep={pattern}"));
        if shake == "none" {
            // Every file is carried, so what any of them imports or needs
            // is the program's.
            keep("*");
        } else {
            for pattern in &self.keep {
                keep(pattern);
            }
            if asked.iter().any(|part| part == "lottie") {
                keep("Qt.labs.lottieqt.LottieAnimation");
                keep("Ljos.Lottie.LottieAnimation");
            }
            words.extend(self.keep_style.iter().map(|s| format!("--keep-style={s}")));
        }
        words.extend(update_key.map(|key| format!("--update-key={key}")));
        words.extend(self.locale.iter().map(|l| format!("--locale={l}")));
        words.extend(
            self.subset_font
                .iter()
                .map(|p| format!("--subset-font={p}")),
        );
        let mut said = String::new();
        Check::of(app, &words)
            .and_then(|check| {
                check.reach(&mut |line| {
                    said.push_str(&line);
                    said.push('\n');
                })
            })
            .with_context(|| format!("cannot tell what {} reaches", app.display()))?;
        Ok(Report::read(&said))
    }

    /// Whether the program is built without the JS engine, and says why.
    fn leaves_js_out(&self, report: &Report, malleable: bool) -> bool {
        if self.js {
            outln!("keeps the JS engine (--js)");
        } else if self.no_js {
            if let Some(needs) = report.js.as_ref().filter(|_| !report.runs_without_js()) {
                outln!("{needs}");
            }
            outln!(
                "builds without the JS engine (--no-js): a file that needs it is refused when it loads"
            );
            return true;
        } else if malleable {
            outln!(
                "keeps the JS engine: a program its users change, or one the inspector looks at, may be given QML that needs it"
            );
        } else if self.dylib {
            outln!(
                "keeps the JS engine: a set's runtime is every program's of the set (--no-js leaves it out)"
            );
        } else if report.runs_without_js() {
            outln!("builds without the JS engine: nothing it carries needs it (--js keeps it)");
            return true;
        } else {
            outln!(
                "{}",
                report.js.as_deref().unwrap_or(
                    "keeps the JS engine: ljos check --reaches did not say whether the QML needs it"
                )
            );
        }
        false
    }
}

/// The variable that hands rustc its flags, and what it parts them by:
/// cargo reads `RUSTFLAGS` only where `CARGO_ENCODED_RUSTFLAGS` is not set.
fn flags_variable() -> (&'static str, char) {
    if std::env::var_os("CARGO_ENCODED_RUSTFLAGS").is_some() {
        ("CARGO_ENCODED_RUSTFLAGS", '\x1f')
    } else {
        ("RUSTFLAGS", ' ')
    }
}

/// The key `--update-key` names: the first line of a file, or the key.
fn public_key(asked: &str) -> anyhow::Result<String> {
    let text = if Path::new(asked).is_file() {
        std::fs::read_to_string(asked).with_context(|| format!("cannot read {asked}"))?
    } else {
        asked.to_owned()
    };
    let key: String = text
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .collect::<String>()
        .to_ascii_lowercase();
    if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("--update-key is not a public key file or 64 hex digits");
    }
    Ok(key)
}

fn make_parent(out: &Path) -> anyhow::Result<()> {
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("cannot make {}", parent.display()))?;
    }
    Ok(())
}

/// `out` with more after its name: `app.size.json` beside `app`.
fn beside(out: &Path, more: &str) -> PathBuf {
    let mut path = out.as_os_str().to_owned();
    path.push(more);
    path.into()
}

/// One number for the application's files, by name and content: packed-app
/// is built again when it changes. Cargo's own watch on the directory would
/// also see `target/`, which every build writes in.
fn files_key(app: &Path) -> anyhow::Result<String> {
    let mut files = Vec::new();
    ljos_compiler::files_below(app, |_| true, &mut files)
        .with_context(|| format!("cannot read the files under {}", app.display()))?;
    // A build may keep a file of a directory that is not looked in
    // (`.assets/data.csv`), and the program then carries it.
    let kept = ljos_compiler::root_files(&[app]).map_err(|(path, why)| {
        anyhow::Error::new(why).context(format!("cannot read {}", path.display()))
    })?;
    files.extend(kept.into_iter().flat_map(|root| root.kept));
    files.sort();
    files.dedup();
    let mut hasher = DefaultHasher::new();
    for file in &files {
        file.strip_prefix(app).unwrap_or(file).hash(&mut hasher);
        // One that cannot be read (a link to nothing) is the compile's to
        // report, if it wants it.
        std::fs::read(file).ok().hash(&mut hasher);
    }
    Ok(format!("{:016x}", hasher.finish()))
}

/// Said before a build for size, which is the slow one: how to try a
/// program sooner. A report weighs what ships, so it says nothing.
fn name_trial(profile: &str, report: bool) {
    if profile == "small" && !report {
        eprintln!(
            "ljos: building for size, which optimises the whole program each time; --profile trial builds a larger one sooner, to try"
        );
    }
}

/// This run's turn at `dir`, which every application built with the same
/// Ljós shares. In the user's cache it also ends those of an Ljós no longer
/// used; a target directory of the author's own is theirs to clean, and may
/// be where there are no locks.
fn take_turn(dir: &Path) -> anyhow::Result<Option<kept::Turn>> {
    if !dir.exists() {
        eprintln!(
            "ljos: compiling Ljós into {}, once for every application built with it",
            dir.display()
        );
    }
    let turn = kept::Turn::at(dir, || {
        eprintln!("ljos: waiting for another application's build with the same Ljós");
    });
    if !kept::shared(dir) {
        return Ok(turn.ok());
    }
    let turn = turn.with_context(|| format!("cannot lock {}", dir.display()))?;
    for gone in dir.parent().map(kept::sweep).unwrap_or_default() {
        eprintln!(
            "ljos: removed {}, which no build used for 30 days",
            gone.display()
        );
    }
    Ok(Some(turn))
}

/// The directories an earlier run was stopped before it could remove. One
/// of the last day may be another run's, still building.
fn sweep(work: &Path) {
    const DAY: Duration = Duration::from_secs(24 * 60 * 60);
    let Ok(entries) = std::fs::read_dir(work) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|there| there.modified())
            .ok()
            .and_then(|at| SystemTime::now().duration_since(at).ok())
            .is_some_and(|age| age > DAY);
        if old && entry.file_name().to_string_lossy().starts_with(RUN) {
            // It is only room it takes: what cannot go stays.
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// A directory of this run's own below `work`, which goes with the run.
fn run_directory(work: &Path) -> anyhow::Result<tempfile::TempDir> {
    std::fs::create_dir_all(work).with_context(|| format!("cannot make {}", work.display()))?;
    sweep(work);
    tempfile::Builder::new()
        .prefix(RUN)
        .tempdir_in(work)
        .with_context(|| format!("cannot make a directory in {}", work.display()))
}

/// How the name of a run's own directory begins.
const RUN: &str = ".run.";

impl<'a> Program<'a> {
    /// Cargo's words: the program's, and the same program's with the JS
    /// engine, drawn by the same painters and with the same window parts.
    fn words(&self, target: Option<&str>) -> (Vec<String>, Vec<String>) {
        let words = |js| {
            let (features, defaults) = self.painters.with_defaults(&self.features, js);
            plan::cargo_words(self.profile, &features, defaults, &self.modules, target)
        };
        (words(!self.without_js), words(true))
    }

    /// The machine named to cargo by `--target`. A set's always is: with
    /// none, cargo also gives `RUSTFLAGS` to the build scripts and macros,
    /// which `prefer-dynamic` keeps from starting.
    fn named_target(&self, rust: &Rust<'_>) -> anyhow::Result<Option<String>> {
        Ok(match &self.asked.target {
            None if self.asked.dylib => Some(match self.built_for {
                Some(triple) => triple.to_owned(),
                None => rust.host()?,
            }),
            target => target.clone(),
        })
    }

    /// Whether the report also weighs the program with the JS engine, to
    /// say what leaving it out saves.
    fn weighs_js(&self) -> bool {
        self.without_js && self.asked.report && !self.asked.dylib
    }

    /// The program's name: a set's directory's, or the file's.
    fn file_name(&self) -> String {
        self.out.file_name().map_or_else(
            || self.name.to_owned(),
            |n| n.to_string_lossy().into_owned(),
        )
    }

    /// Rust, with the settings this program is built with.
    fn rust<'t>(&mut self, tree: Option<&'t Tree>) -> Rust<'t>
    where
        'a: 't,
    {
        Rust {
            tree,
            app: self.app,
            settings: std::mem::take(&mut self.settings),
        }
    }

    /// `--dry`: what would be built, as a shell would take it.
    fn say(mut self, tree: Option<&Tree>) -> anyhow::Result<()> {
        let mut line = String::new();
        if self.asked.dylib {
            let (variable, _) = flags_variable();
            let flags = self.settings.get(variable).unwrap_or_default();
            let flags = flags.to_string_lossy();
            line += &if variable == "RUSTFLAGS" {
                format!("RUSTFLAGS='{}' ", flags.replace('\'', r"'\''"))
            } else {
                format!("{variable}={} ", quote(&flags))
            };
        }
        if self.asked.report {
            line += &format!("{}=false ", plan::profile_variable(self.profile, "STRIP"));
        }
        for (name, value) in &self.variables {
            let value = value.to_string_lossy();
            // These two are one of a few words, or nothing.
            let value = match *name {
                "LJOS_APP_UPDATE_KEY" if value.is_empty() => continue,
                "LJOS_APP_SHAKE" | "LJOS_APP_DOCS" => value.into_owned(),
                _ => quote(&value),
            };
            line += &format!("{name}={value} ");
        }
        let rust = self.rust(tree);
        let target = self.named_target(&rust)?;
        let (words, with_js) = self.words(target.as_deref());
        // Cargo's settings, and in a checkout its workspace, are those of
        // the directory it runs in.
        outln!("cd {}", quote(&rust.dir().to_string_lossy()));
        line += &format!(
            "cargo {} --message-format=json-render-diagnostics",
            plan::line(&rust.words(&words))
        );
        outln!("{line}");
        if line.contains("$'") {
            outln!("(that line is for bash: a plain sh does not read its $'…')");
        }
        let out = self.out.display();
        if self.asked.dylib {
            let name = self.file_name();
            let mut libraries: String = self
                .modules
                .iter()
                .map(|module| format!(", lib/ljos/{}", module.file))
                .collect();
            if self.shows_web_pages() {
                libraries += &format!(", Chromium in {}/", chromium::DIR);
            }
            outln!(
                "into {out}: bin/{name}, lib/libljos_dylib<hash>.so and lib/libstd<hash>.so, the ones bin/{name} needs{libraries}, each stripped, and {}, which names the modules the runtime may load",
                set::MANIFEST
            );
        } else {
            outln!("into {out}");
        }
        if self.asked.report {
            const WHAT: &str = "the stripped size, the size under gzip -9, the sections (.text, .rodata, .eh_frame, .gcc_except_table, .rela.dyn, .data.rel.ro) and the symbols by crate and by family";
            if self.asked.dylib {
                outln!(
                    "would report each file into {out}.size/<file>.size.json and the set's total into {out}.size.json: {WHAT}"
                );
            } else {
                outln!("would report into {out}.size.json: {WHAT}");
            }
        }
        if self.weighs_js() {
            outln!(
                "would also build it with the JS engine (cargo {}) and report that into {out}.with-js.size.json, to say what leaving the engine out saves",
                plan::line(&rust.words(&with_js))
            );
        }
        Ok(())
    }

    fn build(mut self, tree: &Tree) -> anyhow::Result<()> {
        let mut rust = self.rust(Some(tree));
        let host = rust.host()?;
        if let Some(triple) = self.built_for.filter(|triple| *triple != host) {
            machine::name_pkg_config(&mut rust.settings, triple);
        }
        if let Some(triple) = &self.asked.target {
            machine::prepare(&mut rust, triple, &host, self.work)?;
            machine::need_sysroot(&mut rust.settings, triple, &host)?;
        }
        let files = files_key(self.app)?;
        self.variables.push(("LJOS_APP_FILES", files.into()));
        let run = run_directory(self.work)?;
        let target = self.named_target(&rust)?;
        let (words, with_js) = self.words(target.as_deref());
        let build_dir = rust.build_dir()?;
        let _turn = tree.cached.then(|| take_turn(&build_dir)).transpose()?;
        if self.shows_web_pages() && rust.settings.get("CEF_PATH").is_none() {
            // Or the crate that fetches it does so again for every build
            // directory, 1.5 GB each: a kept toolkit's are one a revision.
            let beside = build_dir.parent().filter(|_| tree.cached);
            let place = beside.unwrap_or(&build_dir).join("cef");
            rust.settings.set("CEF_PATH", place);
        }
        name_trial(self.profile, self.asked.report);
        let built = rust.build(&words, &self.variables, &build_dir, run.path())?;
        make_parent(self.out)?;

        let made_for = built.triple.as_deref().unwrap_or(&host);
        let weigher = report::Weigher {
            toolkit: &tree.root,
            profile: self.profile,
            triple: made_for,
            cross: made_for != host,
            rustc: cargo::read(rust.rustc().arg("--version"))?
                .trim()
                .to_owned(),
        };
        if self.asked.dylib {
            let sysroot = cargo::read(rust.rustc().args(["--print", "sysroot"]))?;
            let sources = set::Sources {
                built: &built.program,
                program: &self.file_name(),
                deps: build_dir
                    .join(made_for)
                    .join(set::profile_dir(self.profile))
                    .join("deps"),
                std: Path::new(sysroot.trim())
                    .join("lib/rustlib")
                    .join(made_for)
                    .join("lib"),
                modules: &self.modules,
                chromium: self.shows_web_pages().then_some(&built.chromium),
            };
            return self.lay_out(&sources, &weigher);
        }

        if self.asked.report {
            weigher.weigh(
                &built.program,
                self.out,
                &beside(self.out, ".size.json"),
                self.name,
            )?;
        } else {
            std::fs::copy(&built.program, self.out)
                .with_context(|| format!("cannot write {}", self.out.display()))?;
        }
        let bytes = size_of(self.out)?;
        outln!(
            "{}: {bytes} bytes ({}{}{}{})",
            self.out.display(),
            self.made_as(&weigher),
            if self.features.is_empty() {
                String::new()
            } else {
                format!(", {}", self.features.join(" "))
            },
            if self.without_js {
                ", without the JS engine"
            } else {
                ""
            },
            if self.painters.processor_alone {
                ", drawn on the processor alone"
            } else {
                ""
            }
        );
        if self.weighs_js() {
            let built = rust
                .build(
                    &with_js,
                    &self.variables,
                    &build_dir,
                    &run.path().join("with-js"),
                )
                .context("the program with the JS engine, which the report weighs it against")?;
            let out = beside(self.out, ".with-js");
            weigher.weigh(
                &built.program,
                &out,
                &beside(&out, ".size.json"),
                &format!("{} (with the JS engine)", self.name),
            )?;
            let with = size_of(&out)?;
            outln!(
                "{}: {with} bytes with the JS engine: leaving it out saves {} bytes",
                out.display(),
                i128::from(with) - i128::from(bytes)
            );
        }
        Ok(())
    }

    fn shows_web_pages(&self) -> bool {
        self.modules.iter().any(|module| module.part == "webengine")
    }

    /// How the program was built, for its last line.
    fn made_as(&self, weigher: &report::Weigher<'_>) -> String {
        let mut said = format!("{} profile", self.profile);
        if weigher.cross {
            said += &format!(", {}", weigher.triple);
        }
        said
    }

    fn lay_out(
        &self,
        sources: &set::Sources<'_>,
        weigher: &report::Weigher<'_>,
    ) -> anyhow::Result<()> {
        let out = self.out;
        let (files, id) = sources.files()?;
        set::make_room(out)?;
        set::write_manifest(out, &id, &self.modules)?;
        set::place_data(out, &files)?;
        if self.asked.report {
            let sizes = beside(out, ".size");
            std::fs::create_dir_all(&sizes)
                .with_context(|| format!("cannot make {}", sizes.display()))?;
            let mut reports = Vec::new();
            for file in files.iter().filter(|file| file.code) {
                let name = file.into.rsplit('/').next().unwrap_or(&file.into);
                let json = sizes.join(format!("{name}.size.json"));
                weigher.weigh(&file.from, &out.join(&file.into), &json, &file.into)?;
                reports.push(json);
            }
            weigher.total(&reports, &beside(out, ".size.json"), sources.program)?;
        } else {
            set::strip(out, &files, weigher.cross.then_some(weigher.triple))?;
        }
        make_executable(&out.join("bin").join(sources.program))?;
        if self.shows_web_pages() {
            make_executable(&out.join(chromium::HELPER))?;
        }
        let (mut total, mut data) = (0, 0);
        let names = files.iter().map(|file| (file.into.as_str(), file.code));
        for (name, code) in names.chain([(set::MANIFEST, true)]) {
            let bytes = size_of(&out.join(name))?;
            total += bytes;
            if code {
                outln!("{}/{name}: {bytes} bytes", out.display());
            } else {
                data += bytes;
            }
        }
        if data > 0 {
            outln!(
                "{}/{}: {data} bytes of the files Chromium reads{}",
                out.display(),
                chromium::DIR,
                if self.asked.report {
                    ", which the report leaves out"
                } else {
                    ""
                }
            );
        }
        outln!(
            "{}: {total} bytes in {} files ({}, {})",
            out.display(),
            files.len() + 1,
            self.made_as(weigher),
            self.features.join(" ")
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_read_from_a_file_or_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("app.key.pub");
        let key = "0A".repeat(32);
        std::fs::write(&file, format!(" {key} \nmore\n")).unwrap();
        for asked in [file.to_str().unwrap(), &key] {
            assert_eq!(public_key(asked).unwrap(), "0a".repeat(32));
        }
        assert!(public_key("0a").is_err());
    }

    #[test]
    fn only_the_applications_own_files_make_its_key() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path();
        std::fs::write(app.join("Main.ljos"), "Item {}").unwrap();
        let first = files_key(app).unwrap();
        std::fs::create_dir_all(app.join("target/bundle")).unwrap();
        std::fs::write(app.join("target/bundle/app"), "built").unwrap();
        assert_eq!(files_key(app).unwrap(), first);
        std::fs::write(app.join("Main.ljos"), "Item { }").unwrap();
        let second = files_key(app).unwrap();
        assert_ne!(second, first);
        std::fs::rename(app.join("Main.ljos"), app.join("Other.ljos")).unwrap();
        assert_ne!(files_key(app).unwrap(), second);
    }

    // Windows opens no directory as a file, to say when it was made.
    #[cfg(unix)]
    #[test]
    fn a_run_that_may_still_build_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let run = |name: &str, days: u64| {
            let run = dir.path().join(name);
            std::fs::create_dir(&run).unwrap();
            let at = SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60 + 60);
            std::fs::File::open(&run).unwrap().set_modified(at).unwrap();
            run
        };
        let (old, new, other) = (run(".run.a", 1), run(".run.b", 0), run("sets", 9));
        sweep(dir.path());
        assert!(!old.exists());
        assert!(new.exists() && other.exists());
    }
}
