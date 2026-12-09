//! Icons by name from the desktop's icon theme, as the freedesktop Icon
//! Theme Specification describes it
//! (<https://specifications.freedesktop.org/icon-theme-spec/latest/>).
//!
//! A theme is a directory of that name under one of the base directories
//! (`~/.icons`, `$XDG_DATA_HOME/icons`, each `$XDG_DATA_DIRS/icons`,
//! `/usr/share/pixmaps`). Its `index.theme`, from the first base directory
//! that has one, lists its subdirectories with the size of the icons in
//! each and the themes it inherits from; the subdirectories are looked in
//! under every base directory. A name is found in the theme, then in what
//! it inherits, then in hicolor, then as a file directly in a base
//! directory: in the subdirectory made for the asked size, else in the
//! one whose size is closest.
//!
//! Nothing is read until a name is asked for, and nothing twice: a
//! theme's index and a directory's listing are kept for as long as the
//! theme is the one installed, and each name's picture by the theme
//! ([`crate::icon_theme`]). Nothing watches the disk: an icon installed
//! while the application runs is found once the desktop changes theme.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ljos_engine::Engine;
use ljos_platform::{PathEnv, Platform};

/// The theme every theme falls back to.
const HICOLOR: &str = "hicolor";

/// The kinds of file looked for, in the specification's order. XPM is
/// not read: the image store has no decoder for it.
const EXTENSIONS: [&str; 2] = ["png", "svg"];

/// The name of the theme to look in: asked for at the first lookup when
/// the desktop has not said it by then.
enum Named {
    Asked(Option<Box<dyn FnOnce() -> Option<String>>>),
    Known(Option<String>),
}

/// The XDG theme installed, and the generation of the icon theme it was
/// installed as: another theme installed since is not this one.
#[derive(Default)]
struct Installed {
    icons: RefCell<Option<(Rc<XdgIcons>, u64)>>,
}

/// Installs the desktop's icon theme as the theme `icon.name` is looked up
/// in. `name` says which theme the desktop uses (`gsettings`, say); it is
/// called at the first lookup, unless [`set_xdg_icon_theme_name`] said the
/// name before. With no name, or a theme that is not installed, names are
/// looked up in hicolor.
pub fn set_xdg_icon_theme(engine: &Engine, name: impl FnOnce() -> Option<String> + 'static) {
    install(engine, Named::Asked(Some(Box::new(name))));
}

/// The desktop names the icon theme it uses, at start or when the user
/// changes it. Installs the desktop's icon theme when the theme installed
/// is another one; a theme no lookup has asked the name of yet takes this
/// one, and a theme of this name stays as it is.
pub fn set_xdg_icon_theme_name(engine: &Engine, name: &str) {
    let installed = engine.extension::<Installed>();
    let current = installed.icons.borrow().clone();
    if let Some((icons, generation)) = current
        && generation == crate::icon_theme::generation(engine)
        && icons.take_name(name)
    {
        return;
    }
    install(engine, Named::Known(Some(name.to_owned())));
}

/// Whether the theme `icon.name` is looked up in is the desktop's: the
/// one [`set_xdg_icon_theme`] or [`set_xdg_icon_theme_name`] installed, not
/// replaced since.
pub fn has_xdg_icon_theme(engine: &Engine) -> bool {
    let installed = engine.extension::<Installed>();
    let current = installed.icons.borrow();
    current
        .as_ref()
        .is_some_and(|(_, generation)| *generation == crate::icon_theme::generation(engine))
}

fn install(engine: &Engine, named: Named) {
    let icons = Rc::new(XdgIcons {
        platform: Platform::of(engine),
        named: RefCell::new(named),
        lookup: OnceCell::new(),
    });
    let drawer = Rc::clone(&icons);
    let generation = crate::icon_theme::install(
        engine,
        Rc::new(move |name, shown, _| drawer.draw(name, shown)),
    );
    *engine.extension::<Installed>().icons.borrow_mut() = Some((icons, generation));
}

/// One theme, looked up in.
struct XdgIcons {
    platform: Rc<Platform>,
    named: RefCell<Named>,
    /// Made at the first lookup, from the directories the application had
    /// then.
    lookup: OnceCell<Lookup>,
}

impl XdgIcons {
    /// Whether this theme is now the one called `name`: it is when no
    /// lookup has asked its name yet, or when that was its name.
    fn take_name(&self, name: &str) -> bool {
        let mut named = self.named.borrow_mut();
        match &*named {
            Named::Asked(_) => {
                *named = Named::Known(Some(name.to_owned()));
                true
            }
            Named::Known(known) => known.as_deref() == Some(name),
        }
    }

    fn name(&self) -> Option<String> {
        let mut named = self.named.borrow_mut();
        if let Named::Asked(ask) = &mut *named {
            let name = ask.take().and_then(|ask| ask());
            *named = Named::Known(name.filter(|n| !n.is_empty()));
        }
        match &*named {
            Named::Known(name) => name.clone(),
            Named::Asked(_) => None,
        }
    }

    fn draw(&self, icon: &str, shown: u32) -> Option<Vec<u8>> {
        let lookup = self.lookup.get_or_init(|| {
            let env = self.platform.env();
            Lookup::new(base_dirs(&env), self.name().as_deref())
        });
        std::fs::read(lookup.find(icon, shown)?).ok()
    }
}

/// The base directories, most wanted first, as the files the application
/// reads them at.
fn base_dirs(env: &PathEnv) -> Vec<PathBuf> {
    let mut dirs = vec![env.home.join(".icons"), env.data_home().join("icons")];
    dirs.extend(env.data_dirs().into_iter().map(|d| d.join("icons")));
    dirs.push(PathBuf::from("/usr/share/pixmaps"));
    let mut seen = HashSet::new();
    dirs.into_iter()
        .filter_map(|d| env.real(&d).ok())
        .filter(|d| seen.insert(d.clone()))
        .collect()
}

/// How a subdirectory's icons fit a size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Fixed,
    Scalable,
    Threshold,
}

/// A subdirectory of a theme, as its `index.theme` says.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Subdir {
    path: String,
    size: u32,
    scale: u32,
    kind: Kind,
    min: u32,
    max: u32,
    threshold: u32,
}

impl Subdir {
    /// The specification's DirectoryMatchesSize, for a scale of 1.
    fn matches(&self, size: u32) -> bool {
        if self.scale != 1 {
            return false;
        }
        match self.kind {
            Kind::Fixed => self.size == size,
            Kind::Scalable => (self.min..=self.max).contains(&size),
            Kind::Threshold => (self.size.saturating_sub(self.threshold)
                ..=self.size.saturating_add(self.threshold))
                .contains(&size),
        }
    }

    /// The specification's DirectorySizeDistance, for a scale of 1. For a
    /// Threshold directory it is the distance from the sizes within the
    /// threshold, which DirectoryMatchesSize takes as its own. The sizes
    /// come from an `index.theme`, so a huge one saturates rather than
    /// overflows: it is just far away.
    fn distance(&self, size: u32) -> u32 {
        let outside = |low: u32, high: u32| {
            if size < low {
                low - size
            } else {
                size.saturating_sub(high)
            }
        };
        match self.kind {
            Kind::Fixed => self.size.saturating_mul(self.scale).abs_diff(size),
            Kind::Scalable => outside(
                self.min.saturating_mul(self.scale),
                self.max.saturating_mul(self.scale),
            ),
            Kind::Threshold => outside(
                self.size
                    .saturating_sub(self.threshold)
                    .saturating_mul(self.scale),
                self.size
                    .saturating_add(self.threshold)
                    .saturating_mul(self.scale),
            ),
        }
    }
}

/// A theme's `index.theme`.
#[derive(Debug, Default, PartialEq, Eq)]
struct Index {
    inherits: Vec<String>,
    subdirs: Vec<Subdir>,
}

impl Index {
    /// Reads an `index.theme`: the `[Icon Theme]` group's `Inherits`,
    /// `Directories` and `ScaledDirectories`, then each directory's group.
    /// A directory with no `Size` is left out, as the specification makes
    /// it required, and so is one whose path would leave the theme's
    /// directory (absolute, or with `..` in it), as a theme or icon name
    /// that would is none.
    fn parse(text: &str) -> Index {
        let mut groups: HashMap<&str, HashMap<&str, &str>> = HashMap::new();
        let mut group = None;
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                group = Some(name);
                groups.entry(name).or_default();
            } else if let (Some(group), Some((key, value))) = (group, line.split_once('=')) {
                groups
                    .entry(group)
                    .or_default()
                    .entry(key.trim())
                    .or_insert(value.trim());
            }
        }
        let list = |value: Option<&&str>| -> Vec<String> {
            value
                .map(|v| {
                    v.split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default()
        };
        let Some(theme) = groups.get("Icon Theme") else {
            return Index::default();
        };
        let mut dirs = list(theme.get("Directories"));
        dirs.extend(list(theme.get("ScaledDirectories")));
        let mut seen = HashSet::new();
        let subdirs = dirs
            .into_iter()
            .filter(|d| seen.insert(d.clone()))
            .filter(|d| within_theme(d))
            .filter_map(|path| {
                let keys = groups.get(path.as_str())?;
                let number = |key: &str| keys.get(key).and_then(|v| v.parse::<u32>().ok());
                let size = number("Size")?;
                let kind = match keys.get("Type").copied() {
                    Some("Fixed") => Kind::Fixed,
                    Some("Scalable") => Kind::Scalable,
                    _ => Kind::Threshold,
                };
                Some(Subdir {
                    size,
                    scale: number("Scale").unwrap_or(1).max(1),
                    kind,
                    min: number("MinSize").unwrap_or(size),
                    max: number("MaxSize").unwrap_or(size),
                    threshold: number("Threshold").unwrap_or(2),
                    path,
                })
            })
            .collect();
        Index {
            inherits: list(theme.get("Inherits")),
            subdirs,
        }
    }
}

/// Whether a subdirectory path from an `index.theme` stays inside the
/// theme's directory once joined onto it: relative, and only names (no
/// `..`, no root, no `.`).
fn within_theme(path: &str) -> bool {
    let path = Path::new(path);
    path.components().next().is_some()
        && path
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
}

/// Finds icons by name in one theme and what it falls back to.
struct Lookup {
    bases: Vec<PathBuf>,
    /// The themes to look in, in order: the theme, what it inherits
    /// (depth first, each once), then hicolor. A theme with no index in
    /// any base directory is not there.
    themes: Vec<(String, Index)>,
    /// The names of the files in each directory looked in, read the first
    /// time it is looked in; `None` for one that is not there.
    listings: RefCell<HashMap<PathBuf, Option<HashSet<String>>>>,
    reads: Cell<u32>,
}

impl Lookup {
    fn new(bases: Vec<PathBuf>, theme: Option<&str>) -> Lookup {
        let mut lookup = Lookup {
            bases,
            themes: Vec::new(),
            listings: RefCell::default(),
            reads: Cell::new(0),
        };
        let mut seen = HashSet::new();
        if let Some(theme) = theme {
            lookup.add_theme(theme, &mut seen);
        }
        lookup.add_theme(HICOLOR, &mut seen);
        lookup
    }

    fn add_theme(&mut self, name: &str, seen: &mut HashSet<String>) {
        // A name is a directory's: one that would leave the base is none.
        if name.is_empty() || name.contains('/') || name == "." || name == ".." {
            return;
        }
        if !seen.insert(name.to_owned()) {
            return;
        }
        let Some(index) = self
            .bases
            .iter()
            .find_map(|base| std::fs::read_to_string(base.join(name).join("index.theme")).ok())
        else {
            return;
        };
        let index = Index::parse(&index);
        let inherits = index.inherits.clone();
        self.themes.push((name.to_owned(), index));
        for parent in inherits {
            self.add_theme(&parent, seen);
        }
    }

    /// Whether `dir` has the file `name`.
    fn has(&self, dir: &Path, name: &str) -> bool {
        let mut listings = self.listings.borrow_mut();
        let listing = listings.entry(dir.to_path_buf()).or_insert_with(|| {
            self.reads.set(self.reads.get() + 1);
            let entries = std::fs::read_dir(dir).ok()?;
            Some(
                entries
                    .filter_map(|e| e.ok()?.file_name().into_string().ok())
                    .collect(),
            )
        });
        listing.as_ref().is_some_and(|files| files.contains(name))
    }

    /// The file of the icon `icon` for `size` pixels, if any theme has it.
    fn find(&self, icon: &str, size: u32) -> Option<PathBuf> {
        if icon.is_empty() || icon.contains('/') || icon.starts_with('.') {
            return None;
        }
        self.themes
            .iter()
            .find_map(|(name, index)| self.in_theme(icon, size, name, index))
            .or_else(|| self.unthemed(icon))
    }

    /// The specification's LookupIcon: a file in a directory made for the
    /// size, else the one in the directory whose size is closest.
    fn in_theme(&self, icon: &str, size: u32, theme: &str, index: &Index) -> Option<PathBuf> {
        let file_in = |subdir: &Subdir| -> Option<PathBuf> {
            self.bases.iter().find_map(|base| {
                let dir = base.join(theme).join(&subdir.path);
                EXTENSIONS.iter().find_map(|ext| {
                    let file = format!("{icon}.{ext}");
                    self.has(&dir, &file).then(|| dir.join(file))
                })
            })
        };
        if let Some(found) = index
            .subdirs
            .iter()
            .filter(|s| s.matches(size))
            .find_map(file_in)
        {
            return Some(found);
        }
        let mut closest: Option<(u32, PathBuf)> = None;
        for subdir in &index.subdirs {
            let distance = subdir.distance(size);
            if closest.as_ref().is_some_and(|(d, _)| *d <= distance) {
                continue;
            }
            if let Some(file) = file_in(subdir) {
                closest = Some((distance, file));
            }
        }
        closest.map(|(_, file)| file)
    }

    /// The specification's LookupFallbackIcon: the file directly in a base
    /// directory.
    fn unthemed(&self, icon: &str) -> Option<PathBuf> {
        self.bases.iter().find_map(|base| {
            EXTENSIONS.iter().find_map(|ext| {
                let file = format!("{icon}.{ext}");
                self.has(base, &file).then(|| base.join(file))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../features/fixtures/xdg-icon-themes/icons")
    }

    fn found(lookup: &Lookup, icon: &str, size: u32) -> Option<String> {
        let base = fixture();
        lookup
            .find(icon, size)
            .map(|p| p.strip_prefix(&base).unwrap().display().to_string())
    }

    fn subdir(kind: Kind, size: u32, min: u32, max: u32) -> Subdir {
        Subdir {
            path: "d".into(),
            size,
            scale: 1,
            kind,
            min,
            max,
            threshold: 2,
        }
    }

    #[test]
    fn an_index_lists_its_directories_and_parents() {
        let index = Index::parse(
            "# a theme\n[Icon Theme]\nName=T\nInherits=A, B\nDirectories=16x16/apps,scalable/apps,nosize\n\
             ScaledDirectories=16x16@2/apps\n\n[16x16/apps]\nSize=16\nType=Fixed\n\n\
             [scalable/apps]\nSize=48\nType=Scalable\nMinSize=8\nMaxSize=512\n\n\
             [16x16@2/apps]\nSize=16\nScale=2\n\n[nosize]\nType=Fixed\n",
        );
        assert_eq!(index.inherits, ["A", "B"]);
        let dirs: Vec<_> = index.subdirs.iter().map(|s| s.path.as_str()).collect();
        assert_eq!(dirs, ["16x16/apps", "scalable/apps", "16x16@2/apps"]);
        assert_eq!(index.subdirs[0].kind, Kind::Fixed);
        assert_eq!((index.subdirs[1].min, index.subdirs[1].max), (8, 512));
        let scaled = &index.subdirs[2];
        assert_eq!(
            (scaled.kind, scaled.scale, scaled.threshold),
            (Kind::Threshold, 2, 2)
        );
        assert_eq!(Index::parse("[Other]\nInherits=x\n"), Index::default());
    }

    #[test]
    fn a_directory_that_would_leave_the_theme_is_left_out() {
        let index = Index::parse(
            "[Icon Theme]\nDirectories=../../etc,/usr/share/icons/x,a/../../b,ok/apps,./here\n\
             [../../etc]\nSize=16\n[/usr/share/icons/x]\nSize=16\n[a/../../b]\nSize=16\n\
             [ok/apps]\nSize=16\n[./here]\nSize=16\n",
        );
        let dirs: Vec<_> = index.subdirs.iter().map(|s| s.path.as_str()).collect();
        assert_eq!(dirs, ["ok/apps"]);
    }

    #[test]
    fn huge_sizes_from_an_index_saturate() {
        let index = Index::parse(
            "[Icon Theme]\nDirectories=f,s,t\n\
             [f]\nSize=4294967295\nScale=4294967295\nType=Fixed\n\
             [s]\nSize=16\nMinSize=4294967295\nMaxSize=4294967295\nScale=2\nType=Scalable\n\
             [t]\nSize=4294967295\nThreshold=1\nScale=3\n",
        );
        assert_eq!(index.subdirs.len(), 3);
        for subdir in &index.subdirs {
            assert!(!subdir.matches(16), "{subdir:?}");
            assert_eq!(subdir.distance(16), u32::MAX - 16, "{subdir:?}");
        }
        let wide = Subdir {
            threshold: u32::MAX,
            ..subdir(Kind::Threshold, u32::MAX, 0, 0)
        };
        assert!(wide.matches(16) && wide.matches(u32::MAX));
        assert_eq!(wide.distance(16), 0);
    }

    #[test]
    fn a_directory_matches_the_sizes_its_type_says() {
        let fixed = subdir(Kind::Fixed, 16, 16, 16);
        assert!(fixed.matches(16) && !fixed.matches(17));
        let scalable = subdir(Kind::Scalable, 48, 8, 512);
        assert!(scalable.matches(8) && scalable.matches(512) && !scalable.matches(600));
        let threshold = subdir(Kind::Threshold, 24, 24, 24);
        assert!(threshold.matches(22) && threshold.matches(26) && !threshold.matches(27));
        let scaled = Subdir {
            scale: 2,
            ..subdir(Kind::Fixed, 16, 16, 16)
        };
        assert!(
            !scaled.matches(16),
            "a scale of 2 is not the asked scale of 1"
        );
    }

    #[test]
    fn the_distance_is_from_the_sizes_a_directory_has() {
        assert_eq!(subdir(Kind::Fixed, 16, 16, 16).distance(24), 8);
        assert_eq!(subdir(Kind::Fixed, 48, 48, 48).distance(24), 24);
        let scalable = subdir(Kind::Scalable, 48, 8, 64);
        assert_eq!(
            (
                scalable.distance(4),
                scalable.distance(32),
                scalable.distance(70)
            ),
            (4, 0, 6)
        );
        let threshold = subdir(Kind::Threshold, 24, 24, 24);
        assert_eq!(
            (
                threshold.distance(16),
                threshold.distance(25),
                threshold.distance(32)
            ),
            (6, 0, 6)
        );
        let scaled = Subdir {
            scale: 2,
            ..subdir(Kind::Fixed, 16, 16, 16)
        };
        assert_eq!(scaled.distance(24), 8);
    }

    #[test]
    fn a_name_is_found_in_the_theme_then_its_parents_then_hicolor_then_loose() {
        let lookup = Lookup::new(vec![fixture()], Some("Fjord"));
        let themes: Vec<_> = lookup.themes.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(themes, ["Fjord", "Heidi", "hicolor"]);
        let at = |icon| found(&lookup, icon, 32);
        assert_eq!(
            at("ljos-vector").as_deref(),
            Some("Fjord/scalable/actions/ljos-vector.svg")
        );
        assert_eq!(
            at("ljos-shared").as_deref(),
            Some("Fjord/scalable/actions/ljos-shared.svg")
        );
        assert_eq!(
            at("ljos-inherited").as_deref(),
            Some("Heidi/scalable/actions/ljos-inherited.svg")
        );
        assert_eq!(
            at("ljos-hicolor").as_deref(),
            Some("hicolor/scalable/apps/ljos-hicolor.svg")
        );
        assert_eq!(at("ljos-loose").as_deref(), Some("ljos-loose.svg"));
        assert_eq!(at("no-such-icon"), None);
        for bad in [
            "",
            "../Fjord/index",
            "Fjord/scalable/actions/ljos-vector",
            ".hidden",
        ] {
            assert_eq!(at(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_closest_size_wins() {
        let lookup = Lookup::new(vec![fixture()], Some("Fjord"));
        for (size, dir) in [
            (8, "16x16"),
            (16, "16x16"),
            (24, "16x16"),
            (40, "48x48"),
            (96, "48x48"),
        ] {
            assert_eq!(
                found(&lookup, "ljos-size", size),
                Some(format!("Fjord/{dir}/actions/ljos-size.png")),
                "{size}"
            );
        }
    }

    #[test]
    fn a_theme_that_is_not_there_is_hicolor() {
        let lookup = Lookup::new(vec![fixture()], Some("NoSuchTheme"));
        let themes: Vec<_> = lookup.themes.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(themes, ["hicolor"]);
        assert_eq!(
            found(&lookup, "ljos-shared", 16).as_deref(),
            Some("hicolor/scalable/apps/ljos-shared.svg")
        );
        assert_eq!(found(&lookup, "ljos-vector", 16), None);
        let unnamed = Lookup::new(vec![fixture()], None);
        assert_eq!(unnamed.themes.len(), 1);
        let escaping = Lookup::new(vec![fixture()], Some("../icons/Fjord"));
        assert_eq!(escaping.themes.len(), 1);
    }

    #[test]
    fn each_directory_is_read_once() {
        let lookup = Lookup::new(vec![fixture()], Some("Fjord"));
        lookup.find("no-such-icon", 16);
        let reads = lookup.reads.get();
        assert!(reads > 0);
        lookup.find("no-such-icon", 16);
        lookup.find("ljos-vector", 64);
        assert_eq!(lookup.reads.get(), reads);
    }

    #[test]
    fn a_base_earlier_wins() {
        let earlier = std::env::temp_dir().join(format!("ljos-xdg-icons-{}", std::process::id()));
        let dir = earlier.join("Fjord/scalable/actions");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ljos-shared.svg"), "<svg/>").unwrap();
        let lookup = Lookup::new(vec![earlier.clone(), fixture()], Some("Fjord"));
        assert_eq!(
            lookup.find("ljos-shared", 16),
            Some(dir.join("ljos-shared.svg"))
        );
        // The index is the fixture's: the earlier base has none, and its
        // subdirectories are looked in all the same.
        assert_eq!(lookup.themes[0].1.subdirs.len(), 3);
        std::fs::remove_dir_all(&earlier).unwrap();
    }
}
