//! A program for a device or a panel (docs/research/16-small-devices.md §9,
//! 17-size-tiers.md §2.1): its files and what they run as Rust, and the
//! glyphs it draws baked.

use std::path::{Path, PathBuf};

use ljos_compiler::reach::{self, DynamicKind, ReachFile};
use ljos_compiler::tier::{Checker, Tier};
use ljos_compiler::{Code, FileResult};
use ljos_front::QtTypeOracle;
pub use ljos_glyphs_bake::Style as GlyphStyle;
use ljos_glyphs_bake::{Request, bake};
use ljos_ir::CompiledFile;

use super::{BuildError, tier, write_file};
use crate::compile::{CompileError, Diagnostic, Severity, diagnostics_of};

/// Where `Ljos.Design`'s files are keyed, as its `qmldir` places them.
const DESIGN: &str = "Ljos/Design/";

/// Where the generated Rust finds the runtime: a device's program links
/// the engine itself, as `ljos` needs an operating system.
const RUNTIME: &str = "::ljos_engine::aot";

/// How a program for a device is built: one of the `device` tier, which
/// the application's manifest sets
/// (`tier = "device"` under `[package.metadata.ljos]`). One for a Linux
/// machine with a screen and no window system (`tier = "panel"`) is built
/// the same way, and `ljos_panel` runs it.
///
/// `ljos check` and the editor read the manifest nearest the files they
/// look at. Where the firmware is a package of its own, beside or below an
/// application that is a window's too, that is the application's: check
/// its files for the device with `ljos check --tier device`.
///
/// ```no_run
/// // build.rs
/// # let out = std::path::Path::new("out");
/// ljos::build::Device::of_package(env!("CARGO_MANIFEST_DIR"))
///     .compile_dirs(&["ui".as_ref()], out)
///     .unwrap_or_else(|e| panic!("{e}"));
/// ```
#[derive(Debug, Clone)]
pub struct Device {
    /// The directory of the package that is built, whose manifest sets the
    /// tier.
    package: PathBuf,
    root: String,
    styles: Vec<GlyphStyle>,
    characters: String,
}

/// A program for a device, built and not yet written.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct DeviceProgram {
    /// The files it keeps, by their names: those its root reaches, the
    /// ones of `Ljos.Design` among them.
    pub files: Vec<String>,
    /// What the compiler warns of, in every file of the application.
    pub diagnostics: Vec<Diagnostic>,
    /// What the device may show otherwise than a desktop does, each at the
    /// place that can be changed.
    pub warnings: Vec<String>,
    placed: String,
    compiled: String,
    glyphs: Vec<u8>,
}

/// A program for a device or a panel as [`Device::preview`] makes it, for
/// an engine that runs it as compiled files.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct DevicePreview {
    /// The files it keeps, by their names, as [`DeviceProgram::files`].
    pub files: Vec<String>,
    /// What the compiler warns of, in every file of the application.
    pub diagnostics: Vec<Diagnostic>,
    /// As [`DeviceProgram::warnings`], and each font computed while the
    /// program runs, which is shown in the nearest style that is baked.
    pub warnings: Vec<String>,
    /// The application's files by their keys, with their scripts.
    pub main: Vec<(String, CompiledFile)>,
    /// Those of `Ljos.Design` it uses.
    pub design: Vec<(String, CompiledFile)>,
    /// The glyphs, as `ljos_bare_ui::text::set_glyphs` reads them.
    pub glyphs: Vec<u8>,
}

/// What a program is made from: the files its root reaches, checked for
/// the tier.
struct Reached<'a> {
    kept: Vec<Kept<'a>>,
    diagnostics: Vec<Diagnostic>,
    warnings: Vec<String>,
    glyphs: Vec<u8>,
}

struct Kept<'a> {
    file: &'a FileResult,
    whole: &'a CompiledFile,
    generated: ljos_aot::Generated,
    stripped: CompiledFile,
}

impl Reached<'_> {
    fn files(&self) -> Vec<String> {
        self.kept.iter().map(|kept| kept.file.name()).collect()
    }
}

impl DeviceProgram {
    /// Writes the program into `out_dir`, a build script's `OUT_DIR`, as
    /// the firmware includes it:
    ///
    /// - `files.rs`: the files as `static`s the engine reads where the
    ///   flash has them. `MAIN` is the application's and `DESIGN` those of
    ///   `Ljos.Design` it uses, each as
    ///   `ljos_engine::MapSource::from_placed` takes it.
    /// - `compiled.rs`: their bindings and handlers, `COMPILED`, as
    ///   `ljos_engine::Engine::register_compiled` takes them.
    /// - `glyphs.bake`: the glyphs, as `ljos_bare_ui::text::set_glyphs`
    ///   reads them.
    ///
    /// # Errors
    /// One of them cannot be written.
    pub fn write(&self, out_dir: &Path) -> Result<(), BuildError> {
        write_file(out_dir.join("files.rs"), &self.placed)?;
        write_file(out_dir.join("compiled.rs"), &self.compiled)?;
        write_file(out_dir.join("glyphs.bake"), &self.glyphs)
    }
}

impl Device {
    /// The program of the package in `dir` (a build script's
    /// `CARGO_MANIFEST_DIR`), made from `Main`.
    pub fn of_package(dir: impl Into<PathBuf>) -> Self {
        Self {
            package: dir.into(),
            root: "Main".to_owned(),
            styles: Vec::new(),
            characters: String::new(),
        }
    }

    /// The key of the file the program is made from, `Main` unless told.
    #[must_use]
    pub fn with_root(mut self, root: impl Into<String>) -> Self {
        self.root = root.into();
        self
    }

    /// Bakes `style` too. The styles the files write are baked without it:
    /// this is for a font whose size, weight or family is computed while
    /// the program runs, which is an error until a style is named.
    #[must_use]
    pub fn with_style(mut self, style: GlyphStyle) -> Self {
        self.styles.push(style);
        self
    }

    /// Bakes `characters` too. Those the files write are baked without it,
    /// and printable ASCII: this is for what the program's data holds, or
    /// makes from numbers.
    #[must_use]
    pub fn with_characters(mut self, characters: &str) -> Self {
        self.characters.push_str(characters);
        self
    }

    /// [`compile`](Self::compile), for a build script: writes the program
    /// into `out_dir` ([`DeviceProgram::write`]), prints its warnings as
    /// cargo shows a build script's, and has cargo run the script again
    /// when a file it read changes.
    ///
    /// The package may be in one of `dirs`, as firmware kept beside the
    /// application's files is. Give such a package a target directory that
    /// is not in it: cargo can watch a directory only with all that is
    /// below, so where a build's output or a `.git` is, the files there now
    /// are watched each by itself, and one added beside them is noticed with
    /// the next change of another.
    ///
    /// # Errors
    /// As [`compile`](Self::compile), or a file cannot be written.
    pub fn compile_dirs(
        &self,
        dirs: &[&Path],
        out_dir: &Path,
    ) -> Result<DeviceProgram, BuildError> {
        // Before the compile: one that fails is run again by them too.
        for path in self.read_from(dirs) {
            println!("cargo:rerun-if-changed={}", path.display());
        }
        let program = self.compile(dirs)?;
        for diagnostic in &program.diagnostics {
            eprintln!("{diagnostic}");
        }
        for warning in &program.warnings {
            println!("cargo:warning={}", warning.replace('\n', " "));
        }
        program.write(out_dir)?;
        Ok(program)
    }

    /// Builds the program from the files under each of `dirs`, keyed from
    /// its own root as [`compile_dirs`](super::compile_dirs) keys them, and
    /// `Ljos.Design`'s.
    ///
    /// It keeps the files its root reaches. What of those a device does not
    /// have fails the build where it is written, as `ljos check --tier
    /// device` says it, and so does a file under `dirs` that does not
    /// compile. The device links no font and no catalogue: a character no
    /// font draws fails the build, and a translated text shows as written.
    ///
    /// # Errors
    /// The manifest says neither `device` nor `panel`; a directory cannot be
    /// read; the files do not compile, or use what the tier does not have;
    /// or their glyphs cannot be baked.
    pub fn compile(&self, dirs: &[&Path]) -> Result<DeviceProgram, BuildError> {
        let tier = self.tier()?;
        let results = compiled(dirs)?;
        let reached = self.reached(&results, dirs, tier, false)?;
        let files = reached.files();
        let (design, main): (Vec<_>, Vec<_>) = reached
            .kept
            .iter()
            .map(|kept| (kept.file.key.as_str(), &kept.stripped))
            .partition(|(key, _)| key.starts_with(DESIGN));
        let placed = ljos_compiler::aot::place(&[("MAIN", &main), ("DESIGN", &design)], RUNTIME)?;
        let code: Vec<_> = reached
            .kept
            .iter()
            .map(|kept| (kept.file.key.as_str(), &kept.generated))
            .collect();
        Ok(DeviceProgram {
            files,
            placed,
            compiled: ljos_aot::assemble(RUNTIME, &code),
            diagnostics: reached.diagnostics,
            warnings: reached.warnings,
            glyphs: reached.glyphs,
        })
    }

    /// The program of `tier` (`device` or `panel`) as an author's own
    /// machine shows it (`ljos run --tier`): what [`compile`](Self::compile)
    /// keeps and refuses, with the files as they compile and no Rust, which
    /// an engine with JavaScript runs. No manifest has to set the tier.
    ///
    /// The styles and characters the program's build script names
    /// ([`with_style`](Self::with_style)) are not known here, so a font
    /// computed while the program runs is a warning, not an error.
    ///
    /// # Errors
    /// A directory cannot be read; the files do not compile, or use what
    /// `tier` does not have; or their glyphs cannot be baked.
    pub fn preview(&self, dirs: &[&Path], tier: Tier) -> Result<DevicePreview, BuildError> {
        self.shown(dirs, tier, true)
    }

    /// What [`compile`](Self::compile) would carry for `tier`, before
    /// anything of it is built (`ljos bundle --dry`): as
    /// [`preview`](Self::preview), and a font computed while the program
    /// runs is refused as a build refuses it, unless
    /// [`with_style`](Self::with_style) names its styles.
    ///
    /// # Errors
    /// As [`compile`](Self::compile), but for the manifest, which need not
    /// set the tier.
    pub fn plan(&self, dirs: &[&Path], tier: Tier) -> Result<DevicePreview, BuildError> {
        self.shown(dirs, tier, false)
    }

    fn shown(
        &self,
        dirs: &[&Path],
        tier: Tier,
        lenient: bool,
    ) -> Result<DevicePreview, BuildError> {
        let results = compiled(dirs)?;
        let reached = self.reached(&results, dirs, tier, lenient)?;
        let (design, main) = reached
            .kept
            .iter()
            .map(|kept| (kept.file.key.clone(), kept.whole.clone()))
            .partition(|(key, _)| key.starts_with(DESIGN));
        Ok(DevicePreview {
            files: reached.files(),
            main,
            design,
            diagnostics: reached.diagnostics,
            warnings: reached.warnings,
            glyphs: reached.glyphs,
        })
    }

    /// The files of `results` that the program's root reaches, held to
    /// `tier`, and their glyphs. With `lenient`, a font no build can know
    /// is a warning.
    fn reached<'a>(
        &self,
        results: &'a [FileResult],
        dirs: &[&Path],
        tier: Tier,
        lenient: bool,
    ) -> Result<Reached<'a>, BuildError> {
        let refused = |errors| {
            Err(BuildError::Compile(CompileError::Failed {
                dirs: dirs.iter().map(|dir| dir.to_path_buf()).collect(),
                errors,
            }))
        };
        let (errors, diagnostics): (Vec<_>, Vec<_>) = diagnostics_of(results)
            .into_iter()
            .partition(|d| d.severity == Severity::Error);
        if !errors.is_empty() {
            return refused(errors);
        }

        // The text lets the pass read a binding's script for the names it
        // reads of a module.
        let files: Vec<_> = results
            .iter()
            .filter(|file| !file.replaced)
            .filter_map(|file| Some((file, file.result.as_ref().ok()?)))
            .map(|(file, compiled)| {
                let text = file
                    .path
                    .as_deref()
                    .and_then(|path| ljos_compiler::read_source(path).ok());
                (file, compiled, text)
            })
            .collect();
        let read: Vec<ReachFile<'_>> = files
            .iter()
            .map(|(file, compiled, text)| ReachFile {
                key: &file.key,
                compiled: &compiled.file,
                source: text.as_deref(),
            })
            .collect();
        if !read.iter().any(|file| file.key == self.root) {
            return Err(BuildError::NoRoot {
                root: self.root.clone(),
                dirs: dirs.iter().map(|dir| dir.to_path_buf()).collect(),
            });
        }
        let found = reach::analyse(&read, Some(&self.root), &QtTypeOracle);

        // Every error of the program's own files is told at once.
        let mut errors = Vec::new();
        let checker = Checker::new(tier, &read);
        let mut kept = Vec::new();
        for (file, compiled, _) in &files {
            if file.key != self.root && !found.reach.files.contains(&file.name()) {
                continue;
            }
            // The engine has no JS: the scripts' text and the list of
            // catalogues would take flash and never be read.
            let (generated, stripped) =
                ljos_compiler::aot::generate_stripped(&compiled.file, &QtTypeOracle, RUNTIME);
            // `Ljos.Design` is one module for every tier, and says in its
            // own files what it does without on a device. A file the
            // application has in the place of one is the application's.
            let bundled = file
                .path
                .as_deref()
                .is_some_and(|path| path.starts_with(ljos_design_qml::SOURCES));
            if !bundled && !ljos_compiler::is_generated(&file.key) {
                let scripts = tier::needs_engine(&compiled.file, &generated);
                errors.extend(
                    checker
                        .file(&file.key, &compiled.reads, &scripts)
                        .into_iter()
                        .map(|d| Diagnostic {
                            path: path_of(file),
                            key: file.key.clone(),
                            line: d.span.line,
                            column: d.span.column,
                            severity: Severity::Error,
                            message: d.message,
                        }),
                );
            }
            kept.push(Kept {
                file,
                whole: &compiled.file,
                generated,
                stripped,
            });
        }

        let named = |name: &str| {
            files
                .iter()
                .map(|(file, ..)| *file)
                .find(|f| f.name() == name)
        };
        let shown = |name: &str| {
            named(name)
                .map_or_else(|| PathBuf::from(name), path_of)
                .display()
                .to_string()
        };
        let mut warnings: Vec<String> = found
            .findings
            .iter()
            .filter(|finding| finding.diagnostic.code == Code::FontSize)
            .map(|finding| finding.line(&shown(&finding.file)))
            .collect();
        warnings.extend(self.unfollowed(&found.reach, shown));

        let characters = found.reach.kept_characters(self.characters.chars());
        let (mut request, said) = Request::from_reach(&found.reach, characters, &self.styles);
        for d in said {
            let Some(file) = &d.file else {
                warnings.push(d.message);
                continue;
            };
            if d.severity == ljos_glyphs_bake::Severity::Error && !lenient {
                errors.push(Diagnostic {
                    path: named(file).map_or_else(|| PathBuf::from(file), path_of),
                    key: named(file).map_or_else(|| file.clone(), |f| f.key.clone()),
                    line: d.line,
                    column: d.column,
                    severity: Severity::Error,
                    message: d.message,
                });
            } else {
                warnings.push(format!(
                    "{}:{}:{}: {}",
                    shown(file),
                    d.line,
                    d.column,
                    d.message
                ));
            }
        }
        if !errors.is_empty() {
            return refused(errors);
        }

        for font in self.fonts(dirs)? {
            let bytes =
                std::fs::read(&font).map_err(|source| BuildError::Read { path: font, source })?;
            request.fonts.push(bytes);
        }
        let baked = bake(&request)?;
        warnings.extend(baked.report.diagnostics.into_iter().map(|d| d.message));
        if !baked.report.unbaked.is_empty() {
            return Err(BuildError::Unbaked {
                characters: baked.report.unbaked,
            });
        }

        Ok(Reached {
            kept,
            diagnostics,
            warnings,
            glyphs: baked.bytes,
        })
    }

    /// The tier the package's manifest sets, which is `device` or `panel`.
    fn tier(&self) -> Result<Tier, BuildError> {
        let Some(manifest) = tier::manifest_of(&self.package) else {
            return Err(BuildError::NoManifest {
                package: self.package.clone(),
            });
        };
        match tier::set_by(Some(&manifest))? {
            tier @ (Tier::Device | Tier::Panel) => Ok(tier),
            set => Err(BuildError::NotADevice { manifest, set }),
        }
    }

    /// What the program names that the build could not follow: it may not
    /// have what the device then asks for.
    fn unfollowed(&self, reach: &reach::Reach, shown: impl Fn(&str) -> String) -> Vec<String> {
        let mut warnings = Vec::new();
        for d in &reach.dynamic {
            let why = match d.kind {
                DynamicKind::Loader | DynamicKind::Component | DynamicKind::Type => {
                    "this component is named by a value computed while the program runs: the \
                     program keeps only the files that are named outright. Name the component"
                }
                DynamicKind::Glyph if self.characters.is_empty() => {
                    "this character is made from its number while the program runs, so its glyph \
                     may not be baked: name those it may be with `Device::with_characters`"
                }
                // Told by the bake, or of what a device does not have.
                _ => continue,
            };
            warnings.push(format!("{}:{}:{}: {why}", shown(&d.file), d.line, d.column));
        }
        for (file, names) in &reach.unresolved {
            for name in names {
                warnings.push(format!(
                    "{}: {name} is not found, so the program may lack what it needs",
                    shown(file)
                ));
            }
        }
        warnings
    }

    /// The font files the application brings.
    fn fonts(&self, dirs: &[&Path]) -> Result<Vec<PathBuf>, BuildError> {
        let mut fonts = Vec::new();
        for dir in dirs {
            let mut here = Vec::new();
            ljos_compiler::files_below_naming(dir, is_font, &mut here)
                .map_err(|(path, source)| BuildError::Read { path, source })?;
            if let Some(package) = self.package_below(dir) {
                here.retain(|font| {
                    !font
                        .canonicalize()
                        .is_ok_and(|font| font.starts_with(&package))
                });
            }
            fonts.append(&mut here);
        }
        Ok(fonts)
    }

    /// The package's directory where it is below `dir`: what is in it is
    /// the firmware's, not the application's.
    fn package_below(&self, dir: &Path) -> Option<PathBuf> {
        let package = self.package.canonicalize().ok()?;
        let dir = dir.canonicalize().ok()?;
        (package != dir && package.starts_with(&dir)).then_some(package)
    }

    /// What the build reads, for cargo to watch.
    fn read_from(&self, dirs: &[&Path]) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        paths.extend(tier::manifest_of(&self.package));
        for dir in dirs {
            watched(dir, &mut paths);
        }
        watched(Path::new(ljos_design_qml::SOURCES), &mut paths);
        paths
    }
}

/// Every file under `dirs` compiled, and `Ljos.Design`'s.
fn compiled(dirs: &[&Path]) -> Result<Vec<FileResult>, BuildError> {
    let mut roots = dirs.to_vec();
    roots.push(Path::new(ljos_design_qml::SOURCES));
    Ok(
        ljos_compiler::compile_roots_styled(&roots, QtTypeOracle, None)
            .map_err(CompileError::from)?,
    )
}

fn path_of(file: &FileResult) -> PathBuf {
    file.path
        .clone()
        .unwrap_or_else(|| PathBuf::from(file.name()))
}

fn is_font(path: &Path) -> bool {
    path.to_str().is_some_and(reach::is_font_file)
}

/// Adds `dir` to `paths`, or, where there is an [output](is_output) below it, each
/// file and directory of it that is none: cargo looks through the whole of a
/// directory it is told of, and one with a target directory in it would
/// never be unchanged.
fn watched(dir: &Path, paths: &mut Vec<PathBuf>) {
    if let Some(parts) = parts_beside_output(dir) {
        paths.extend(parts);
    } else {
        paths.push(dir.to_owned());
    }
}

/// What of `dir` is no [output](is_output), or none where that is all of it.
fn parts_beside_output(dir: &Path) -> Option<Vec<PathBuf>> {
    // One that cannot be read is the compile's to refuse.
    let mut entries: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    let mut whole = true;
    let mut parts = Vec::new();
    for entry in entries {
        let path = entry.path();
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            // A link to a directory is not entered, as no walk enters it.
            if path.is_dir() {
                whole = false;
            } else {
                parts.push(path);
            }
        } else if is_output(&path, &entry.file_name().to_string_lossy()) {
            whole = false;
        } else if let Some(more) = parts_beside_output(&path) {
            whole = false;
            parts.extend(more);
        } else {
            parts.push(path);
        }
    }
    (!whole).then_some(parts)
}

/// Whether the directory `path`, whose name is `name`, is written while the
/// application is not: a build's output, which is one the compile's walk
/// skips by its name or a target directory of another name, which cargo
/// tags, or git's own, whose index every `git add` writes. What another tool
/// keeps under a name with a dot changes seldom, and is no reason to miss a
/// file added beside it.
fn is_output(path: &Path, name: &str) -> bool {
    name == ".git"
        || (ljos_compiler::skipped_dir(name) && !name.starts_with('.'))
        || path.join("CACHEDIR.TAG").is_file()
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::Device;

    /// A directory by the path the manifest is found by, which has no link
    /// in it.
    fn directory() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let path = dir.path().canonicalize().expect("it is there");
        (dir, path)
    }

    fn write(root: &Path, name: &str) {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("its directory");
        std::fs::write(path, "").expect("written");
    }

    /// What of `dir` cargo is told of, by the names below it.
    fn watched(package: &Path, dir: &Path) -> Vec<String> {
        Device::of_package(package)
            .read_from(&[dir])
            .iter()
            .filter_map(|path| path.strip_prefix(dir).ok())
            .map(|path| path.display().to_string())
            .collect()
    }

    #[test]
    fn a_directory_with_a_builds_output_in_it_is_watched_without_the_output() {
        let (_dir, app) = directory();
        for name in [
            "Main.ljos",
            "parts/Dial.ljos",
            "logic/target/debug/out",
            "logic/time.ts",
            "device/Cargo.toml",
            "device/Gauge.ljos",
            "device/out/CACHEDIR.TAG",
        ] {
            write(&app, name);
        }
        assert_eq!(
            watched(&app.join("device"), &app),
            [
                "device/Cargo.toml",
                "Main.ljos",
                "device/Cargo.toml",
                "device/Gauge.ljos",
                "logic/time.ts",
                "parts"
            ]
        );
    }

    /// A file added to a directory that is watched whole runs the script
    /// again, and the compile reads what is in the firmware's too.
    #[test]
    fn a_directory_with_firmware_in_it_is_watched_whole() {
        let (_dir, app) = directory();
        for name in ["Main.ljos", ".idea/app.iml", "device/Cargo.toml"] {
            write(&app, name);
        }
        assert_eq!(
            watched(&app.join("device"), &app),
            ["device/Cargo.toml", ""]
        );
    }

    /// `git add` writes the index, and changes nothing the build reads.
    #[test]
    fn a_repository_is_watched_without_what_git_keeps() {
        let (_dir, app) = directory();
        for name in ["Cargo.toml", "Main.ljos", ".git/index", "parts/Dial.ljos"] {
            write(&app, name);
        }
        assert_eq!(
            watched(&app, &app),
            ["Cargo.toml", "Cargo.toml", "Main.ljos", "parts"]
        );
    }

    #[test]
    fn a_directory_that_is_all_the_applications_is_watched_whole() {
        let (_dir, package) = directory();
        write(&package, "Cargo.toml");
        write(&package, "ui/Main.ljos");
        write(&package, "ui/parts/Dial.ljos");
        assert_eq!(watched(&package, &package.join("ui")), [""]);
    }

    /// Its fonts too are not the application's.
    #[test]
    fn the_fonts_are_those_of_the_application() {
        let (_dir, app) = directory();
        for name in ["b.ttf", "a/a.otf", "device/f.ttf", "target/g.ttf", "x.txt"] {
            write(&app, name);
        }
        let fonts = Device::of_package(app.join("device"))
            .fonts(&[&app])
            .expect("the directory is read");
        assert_eq!(fonts, [app.join("a/a.otf"), app.join("b.ttf")]);
    }
}
