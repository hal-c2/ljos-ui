//! `StandardPaths` (QtCore): where the system keeps a user's documents,
//! settings and caches. On Linux these follow the XDG base directories and
//! user directories, with the fallbacks Qt uses when a variable is unset;
//! on macOS they are the home's `Library` directories, as Qt's table for
//! macOS names them, and no XDG variable is read.
//!
//! What is read from the process environment is a [`PathEnv`], which a
//! test replaces with a home of its own; `root` then puts every file the
//! application touches under a directory of the test's.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ljos_engine::{Atom, Cx, LjosObject, Value, ljos_impl, ljos_singleton};

use crate::platform::Platform;

/// Where the user's directories are, and what the environment says of
/// them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PathEnv {
    pub home: PathBuf,
    /// `XDG_*`, `TMPDIR` and `PATH`, as the process had them.
    pub vars: HashMap<String, String>,
    /// Set by tests: a path the application names, `/home/user/x`, is
    /// the file `root/home/user/x`. URLs keep the named path.
    pub root: Option<PathBuf>,
    /// The user's directories are macOS's: `~/Library/Preferences`,
    /// `Application Support` and `Caches`.
    pub library: bool,
    /// The directories are the application's alone, as a phone's are: no
    /// location adds the organization's or the application's name below
    /// them, as Qt's table for Android has it.
    pub own: bool,
}

/// Names the user's real home in a run that moved its directories (a test
/// harness, an off-screen sandbox): nothing the run does may write in that
/// home's configuration, data, state or cache directories.
pub const GUARD_HOME_VAR: &str = "LJOS_GUARD_HOME";

const VARS: [&str; 9] = [
    "XDG_CONFIG_HOME",
    "XDG_CONFIG_DIRS",
    "XDG_DATA_HOME",
    "XDG_DATA_DIRS",
    "XDG_CACHE_HOME",
    "XDG_STATE_HOME",
    "XDG_RUNTIME_DIR",
    "TMPDIR",
    "PATH",
];

impl PathEnv {
    /// What the running process has.
    pub fn from_process() -> PathEnv {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/"));
        let vars = VARS
            .iter()
            .filter_map(|k| Some(((*k).to_owned(), std::env::var(k).ok()?)))
            .collect();
        PathEnv {
            home,
            vars,
            root: None,
            library: cfg!(target_os = "macos"),
            own: false,
        }
    }

    /// What the running process has, kept away from a home it must not
    /// write in: a test binary's own (one under `target/*/deps`) and the
    /// one a harness names in [`GUARD_HOME_VAR`].
    pub fn for_process() -> PathEnv {
        let guard = std::env::var_os(GUARD_HOME_VAR)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute());
        let test_binary = std::env::current_exe().is_ok_and(|exe| {
            exe.parent()
                .and_then(Path::file_name)
                .is_some_and(|d| d == "deps")
        });
        PathEnv::from_process().guarded(
            guard.as_deref(),
            test_binary,
            &std::env::temp_dir().join(format!("ljos-{}", std::process::id())),
        )
    }

    /// This environment, or a fresh home under `temp` when it would write
    /// in `guard`'s directories or belongs to a test. Only the
    /// directories a home falls back to are guarded, so a harness may
    /// keep its sandbox under the user's home; a relative or empty XDG
    /// variable, which falls back to them, is what leaked before.
    fn guarded(self, guard: Option<&Path>, test_binary: bool, temp: &Path) -> PathEnv {
        let reaches = guard.is_some_and(|home| {
            let own = PathEnv {
                home: home.to_path_buf(),
                library: self.library,
                ..PathEnv::default()
            }
            .homes();
            self.homes()
                .iter()
                .any(|dir| own.iter().any(|o| dir.starts_with(o)))
        });
        if !reaches && !test_binary {
            return self;
        }
        if reaches {
            // Said once, where the harness's log keeps it: the run goes on,
            // but whatever set its directories left one in the user's home.
            eprintln!(
                "ljos: {GUARD_HOME_VAR} is {}, and this run would write there; it writes under {} instead",
                guard.unwrap_or(Path::new("")).display(),
                temp.display()
            );
        }
        let kept = [
            "PATH",
            "TMPDIR",
            "XDG_RUNTIME_DIR",
            "XDG_CONFIG_DIRS",
            "XDG_DATA_DIRS",
        ];
        PathEnv {
            home: temp.join("ljos-home"),
            vars: self
                .vars
                .into_iter()
                .filter(|(k, _)| kept.contains(&k.as_str()))
                .collect(),
            root: self.root,
            library: self.library,
            own: self.own,
        }
    }

    /// An application that the system gives directories of its own, as a
    /// phone does: `files`, which only it reads and which goes with it,
    /// and `cache`, which the system may empty. Every location is in one
    /// of them; there is no user's home to reach (a phone's shared files
    /// are the system's pickers').
    pub fn application(files: &Path, cache: &Path) -> PathEnv {
        let path = |p: PathBuf| p.to_string_lossy().into_owned();
        let vars = [
            ("XDG_DATA_HOME", path(files.to_path_buf())),
            ("XDG_CONFIG_HOME", path(files.join("settings"))),
            ("XDG_STATE_HOME", path(files.join("state"))),
            ("XDG_CACHE_HOME", path(cache.to_path_buf())),
            ("XDG_RUNTIME_DIR", path(cache.join("run"))),
            ("XDG_DATA_DIRS", path(files.to_path_buf())),
            ("XDG_CONFIG_DIRS", path(files.join("settings"))),
            ("TMPDIR", path(cache.join("tmp"))),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v))
        .collect();
        PathEnv {
            home: files.to_path_buf(),
            vars,
            root: None,
            library: false,
            own: true,
        }
    }

    /// A user whose home is `home`, with no XDG variables set, whose files
    /// live under `root`.
    pub fn sandbox(home: impl Into<PathBuf>, root: impl Into<PathBuf>) -> PathEnv {
        PathEnv {
            home: home.into(),
            vars: HashMap::new(),
            root: Some(root.into()),
            library: false,
            own: false,
        }
    }

    fn var(&self, key: &str) -> Option<&str> {
        self.vars
            .get(key)
            .map(String::as_str)
            .filter(|v| !v.is_empty())
    }

    /// An XDG directory: the variable if it holds an absolute path, else
    /// `home/fallback`. On macOS, `home/Library/<library>`.
    fn xdg(&self, key: &str, fallback: &str, library: &str) -> PathBuf {
        if self.library {
            return self.home.join("Library").join(library);
        }
        match self.var(key).map(PathBuf::from) {
            Some(p) if p.is_absolute() => p,
            _ => self.home.join(fallback),
        }
    }

    /// A list variable, or its default.
    fn dirs(&self, key: &str, default: &str) -> Vec<PathBuf> {
        self.var(key)
            .unwrap_or(default)
            .split(':')
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .collect()
    }

    /// Resolves a virtual path under the sandbox, or leaves an unrestricted
    /// process path unchanged. One leading slash names the virtual root.
    pub fn real(&self, path: &Path) -> std::io::Result<PathBuf> {
        use std::path::Component;

        let Some(root) = &self.root else {
            return Ok(path.to_path_buf());
        };
        let denied =
            || std::io::Error::new(std::io::ErrorKind::PermissionDenied, "path escapes sandbox");
        // Check foreign platform spellings too: a scenario's URL is not
        // necessarily authored on the platform running it.
        let spelling = path.as_os_str().to_string_lossy();
        if spelling.starts_with("//") || spelling.contains('\\') {
            return Err(denied());
        }
        let relative = path.strip_prefix("/").unwrap_or(path);
        if relative.components().any(|c| match c {
            Component::Normal(name) => matches!(
                name.as_encoded_bytes(), [drive, b':', ..] if drive.is_ascii_alphabetic()
            ),
            Component::CurDir => false,
            _ => true,
        }) {
            return Err(denied());
        }
        let root = root.canonicalize()?;
        let target = root.join(relative);
        let mut ancestor = target.as_path();
        let mut missing = Vec::new();
        loop {
            match std::fs::symlink_metadata(ancestor) {
                Ok(_) => break,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                    missing.push(ancestor.file_name().ok_or_else(denied)?);
                    ancestor = ancestor.parent().ok_or_else(denied)?;
                }
                Err(err) => return Err(err),
            }
        }
        // Existing targets and the existing ancestor of new targets must
        // stay under the root. A dangling symlink fails canonicalization.
        let mut real = ancestor.canonicalize()?;
        if !real.starts_with(&root) {
            return Err(denied());
        }
        for name in missing.into_iter().rev() {
            real.push(name);
        }
        Ok(real)
    }

    pub fn config_home(&self) -> PathBuf {
        self.xdg("XDG_CONFIG_HOME", ".config", "Preferences")
    }

    pub fn data_home(&self) -> PathBuf {
        self.xdg("XDG_DATA_HOME", ".local/share", "Application Support")
    }

    pub fn cache_home(&self) -> PathBuf {
        self.xdg("XDG_CACHE_HOME", ".cache", "Caches")
    }

    pub fn state_home(&self) -> PathBuf {
        self.xdg("XDG_STATE_HOME", ".local/state", "Preferences/State")
    }

    /// The system's data directories, most wanted first: `XDG_DATA_DIRS`,
    /// or the Base Directory Specification's default for it.
    pub fn data_dirs(&self) -> Vec<PathBuf> {
        self.dirs("XDG_DATA_DIRS", "/usr/local/share:/usr/share")
    }

    /// The organization and application a location is named by: none
    /// when the directories are the application's own.
    fn names<'a>(&self, org: &'a str, app: &'a str) -> (&'a str, &'a str) {
        if self.own { ("", "") } else { (org, app) }
    }

    /// The directories the user's own files are written in.
    fn homes(&self) -> [PathBuf; 4] {
        [
            self.config_home(),
            self.data_home(),
            self.cache_home(),
            self.state_home(),
        ]
    }
}

/// Qt's `QStandardPaths::StandardLocation`, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Location {
    Desktop,
    Documents,
    Fonts,
    Applications,
    Music,
    Movies,
    Pictures,
    Temp,
    Home,
    AppLocalData,
    Cache,
    GenericData,
    Runtime,
    Config,
    Download,
    GenericCache,
    GenericConfig,
    AppData,
    AppConfig,
    PublicShare,
    Templates,
    State,
    GenericState,
}

const LOCATIONS: [(Location, &str, &str); 23] = [
    (Location::Desktop, "DesktopLocation", "Desktop"),
    (Location::Documents, "DocumentsLocation", "Documents"),
    (Location::Fonts, "FontsLocation", "Fonts"),
    (
        Location::Applications,
        "ApplicationsLocation",
        "Applications",
    ),
    (Location::Music, "MusicLocation", "Music"),
    (Location::Movies, "MoviesLocation", "Movies"),
    (Location::Pictures, "PicturesLocation", "Pictures"),
    (Location::Temp, "TempLocation", "Temporary Directory"),
    (Location::Home, "HomeLocation", "Home"),
    (
        Location::AppLocalData,
        "AppLocalDataLocation",
        "Application Data",
    ),
    (Location::Cache, "CacheLocation", "Cache"),
    (Location::GenericData, "GenericDataLocation", "Shared Data"),
    (Location::Runtime, "RuntimeLocation", "Runtime"),
    (Location::Config, "ConfigLocation", "Configuration"),
    (Location::Download, "DownloadLocation", "Downloads"),
    (
        Location::GenericCache,
        "GenericCacheLocation",
        "Shared Cache",
    ),
    (
        Location::GenericConfig,
        "GenericConfigLocation",
        "Shared Configuration",
    ),
    // Qt 6.11 calls application data "Application Configuration" here;
    // measured with qml6, and kept so that a label reads the same.
    (
        Location::AppData,
        "AppDataLocation",
        "Application Configuration",
    ),
    (
        Location::AppConfig,
        "AppConfigLocation",
        "Application Configuration",
    ),
    (Location::PublicShare, "PublicShareLocation", "Public"),
    (Location::Templates, "TemplatesLocation", "Templates"),
    (Location::State, "StateLocation", "State"),
    (
        Location::GenericState,
        "GenericStateLocation",
        "Shared State",
    ),
];

impl Location {
    pub fn from_qt(v: i32) -> Option<Location> {
        LOCATIONS.get(usize::try_from(v).ok()?).map(|(l, ..)| *l)
    }

    pub fn display_name(self) -> &'static str {
        LOCATIONS[self as usize].2
    }

    /// Where the application writes, given its organization and name.
    pub fn writable(self, env: &PathEnv, org: &str, app: &str) -> PathBuf {
        let (org, app) = env.names(org, app);
        let own = |base: PathBuf| app_dir(base, org, app);
        if env.library {
            return self.in_library(env, org, app);
        }
        match self {
            Location::Desktop => user_dir(env, self).unwrap_or_else(|| env.home.join("Desktop")),
            Location::PublicShare => user_dir(env, self).unwrap_or_else(|| env.home.join("Public")),
            Location::Templates => {
                user_dir(env, self).unwrap_or_else(|| env.home.join("Templates"))
            }
            Location::Documents => {
                user_dir(env, self).unwrap_or_else(|| env.home.join("Documents"))
            }
            Location::Music => user_dir(env, self).unwrap_or_else(|| env.home.join("Music")),
            Location::Movies => user_dir(env, self).unwrap_or_else(|| env.home.join("Videos")),
            Location::Pictures => user_dir(env, self).unwrap_or_else(|| env.home.join("Pictures")),
            Location::Download => user_dir(env, self).unwrap_or_else(|| env.home.join("Downloads")),
            Location::Fonts => env.data_home().join("fonts"),
            Location::Applications => env.data_home().join("applications"),
            Location::Temp => PathBuf::from(env.var("TMPDIR").unwrap_or("/tmp")),
            Location::Home => env.home.clone(),
            Location::AppLocalData | Location::AppData => own(env.data_home()),
            Location::Cache => own(env.cache_home()),
            Location::GenericData => env.data_home(),
            Location::Runtime => env
                .var("XDG_RUNTIME_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| env.home.join(".run")),
            Location::Config | Location::GenericConfig => env.config_home(),
            Location::GenericCache => env.cache_home(),
            Location::AppConfig => own(env.config_home()),
            Location::State => own(env.state_home()),
            Location::GenericState => env.state_home(),
        }
    }

    /// macOS's: the home's folders by their English names, the rest in
    /// `~/Library`. The state of an application is beside its settings.
    fn in_library(self, env: &PathEnv, org: &str, app: &str) -> PathBuf {
        let home = |name: &str| env.home.join(name);
        let own = |base: PathBuf| app_dir(base, org, app);
        match self {
            Location::Desktop => home("Desktop"),
            Location::Documents => home("Documents"),
            Location::Music => home("Music"),
            Location::Movies => home("Movies"),
            Location::Pictures => home("Pictures"),
            Location::Download => home("Downloads"),
            Location::PublicShare => home("Public"),
            Location::Templates => home("Templates"),
            Location::Applications => home("Applications"),
            Location::Fonts => home("Library/Fonts"),
            Location::Temp => PathBuf::from(env.var("TMPDIR").unwrap_or("/tmp")),
            Location::Home => env.home.clone(),
            Location::AppLocalData | Location::AppData => own(env.data_home()),
            Location::Cache => own(env.cache_home()),
            Location::GenericData | Location::Runtime => env.data_home(),
            Location::Config | Location::GenericConfig => env.config_home(),
            Location::GenericCache => env.cache_home(),
            Location::AppConfig => own(env.config_home()),
            Location::State => own(env.config_home()).join("State"),
            Location::GenericState => env.state_home(),
        }
    }

    /// Every directory looked in, the writable one first.
    pub fn all(self, env: &PathEnv, org: &str, app: &str) -> Vec<PathBuf> {
        let (org, app) = env.names(org, app);
        let mut out = vec![self.writable(env, org, app)];
        if env.library {
            let system = |dir: &str| PathBuf::from("/Library").join(dir);
            match self {
                Location::GenericData => out.push(system("Application Support")),
                Location::AppLocalData | Location::AppData => {
                    out.push(app_dir(system("Application Support"), org, app));
                }
                Location::GenericCache => out.push(system("Caches")),
                Location::Cache => out.push(app_dir(system("Caches"), org, app)),
                Location::Fonts => out.extend([system("Fonts"), "/System/Library/Fonts".into()]),
                Location::Applications => out.push("/Applications".into()),
                _ => {}
            }
            return out;
        }
        let data = || env.data_dirs();
        let config = || env.dirs("XDG_CONFIG_DIRS", "/etc/xdg");
        match self {
            Location::GenericData => out.extend(data()),
            Location::AppLocalData | Location::AppData => {
                out.extend(data().into_iter().map(|d| app_dir(d, org, app)));
            }
            Location::Fonts => out.extend(data().into_iter().map(|d| d.join("fonts"))),
            Location::Applications => {
                out.extend(data().into_iter().map(|d| d.join("applications")));
            }
            Location::Config | Location::GenericConfig => out.extend(config()),
            Location::AppConfig => out.extend(config().into_iter().map(|d| app_dir(d, org, app))),
            _ => {}
        }
        // An application's own directories are its data and its config at
        // once; each is looked in once.
        let mut seen = std::collections::HashSet::new();
        out.retain(|dir| seen.insert(dir.clone()));
        out
    }
}

fn app_dir(base: PathBuf, org: &str, app: &str) -> PathBuf {
    let mut p = base;
    if !org.is_empty() {
        p.push(org);
    }
    if !app.is_empty() {
        p.push(app);
    }
    p
}

/// A directory the user named in `$XDG_CONFIG_HOME/user-dirs.dirs`, as
/// `xdg-user-dirs` writes it. Only the file counts: qml6 reads a
/// `XDG_DESKTOP_DIR` in the environment as nothing.
fn user_dir(env: &PathEnv, location: Location) -> Option<PathBuf> {
    let key = match location {
        Location::Desktop => "XDG_DESKTOP_DIR",
        Location::Documents => "XDG_DOCUMENTS_DIR",
        Location::Download => "XDG_DOWNLOAD_DIR",
        Location::Music => "XDG_MUSIC_DIR",
        Location::Pictures => "XDG_PICTURES_DIR",
        Location::Movies => "XDG_VIDEOS_DIR",
        Location::PublicShare => "XDG_PUBLICSHARE_DIR",
        Location::Templates => "XDG_TEMPLATES_DIR",
        _ => return None,
    };
    let file = env.real(&env.config_home().join("user-dirs.dirs")).ok()?;
    let text = std::fs::read_to_string(file).ok()?;
    let line = text
        .lines()
        .map(str::trim)
        .find_map(|l| l.strip_prefix(key)?.trim_start().strip_prefix('='))?;
    let value = line.trim().trim_matches('"');
    let path = match value.strip_prefix("$HOME") {
        Some(rest) => env.home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(value),
    };
    path.is_absolute().then_some(path)
}

// One way of writing a file's address for every crate: the engine's.
pub use ljos_engine::{encoded_url, file_url, url_path};

/// Looks for `name` on `PATH` (or in `paths`), as an executable file.
fn find_executable(env: &PathEnv, name: &str, paths: &[PathBuf]) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    let candidates: Vec<PathBuf> = if Path::new(name).is_absolute() {
        vec![PathBuf::from(name)]
    } else {
        let dirs = if paths.is_empty() {
            env.dirs("PATH", "/usr/local/bin:/usr/bin:/bin")
        } else {
            paths.to_vec()
        };
        dirs.into_iter().map(|d| d.join(name)).collect()
    };
    candidates
        .into_iter()
        .find(|p| env.real(p).is_ok_and(|p| is_executable(&p)))
}

#[cfg(unix)]
fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(p: &Path) -> bool {
    p.is_file()
}

/// `StandardPaths` (QtCore).
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtCore", name = "StandardPaths", enums = path_enums)]
#[ljos_singleton]
pub struct StandardPaths {}

fn path_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    let locations = LOCATIONS
        .iter()
        .enumerate()
        .map(|(i, (_, name, _))| (*name, i as i64))
        .collect();
    vec![
        ("StandardLocation", locations),
        (
            "LocateOption",
            vec![("LocateFile", 0), ("LocateDirectory", 1)],
        ),
    ]
}

fn location(v: &Value) -> Option<Location> {
    Location::from_qt(v.to_number() as i32)
}

fn with_env<R>(cx: &Cx, f: impl FnOnce(&PathEnv, &str, &str) -> R) -> R {
    let platform = Platform::of(cx.engine);
    let (org, app) = platform.application(cx.engine);
    f(&platform.env(), &org, &app)
}

fn url_value(p: Option<&Path>) -> Value {
    Value::Url(Atom::from(p.map(file_url).unwrap_or_default().as_str()))
}

fn locate_in(cx: &Cx, which: &Value, name: &Value, options: &Value, all: bool) -> Vec<PathBuf> {
    let Some(loc) = location(which) else {
        return Vec::new();
    };
    let name = name.to_js_string().to_string();
    let directory = options.to_number() as i32 & 1 != 0;
    with_env(cx, |env, org, app| {
        let found = loc
            .all(env, org, app)
            .into_iter()
            .map(|d| d.join(&name))
            .filter(|p| {
                let Ok(real) = env.real(p) else {
                    return false;
                };
                if directory {
                    real.is_dir()
                } else {
                    real.exists()
                }
            });
        if all {
            found.collect()
        } else {
            found.take(1).collect()
        }
    })
}

#[ljos_impl]
impl StandardPaths {
    #[ljos(invokable, name = "displayName")]
    fn display_name(_cx: &Cx, which: Value) -> Atom {
        location(&which)
            .map(|l| Atom::from(l.display_name()))
            .unwrap_or_default()
    }

    #[ljos(invokable, name = "writableLocation")]
    fn writable_location(cx: &Cx, which: Value) -> Value {
        let path =
            location(&which).map(|l| with_env(cx, |env, org, app| l.writable(env, org, app)));
        url_value(path.as_deref())
    }

    #[ljos(invokable, name = "standardLocations")]
    fn standard_locations(cx: &Cx, which: Value) -> Value {
        let all = location(&which)
            .map(|l| with_env(cx, |env, org, app| l.all(env, org, app)))
            .unwrap_or_default();
        Value::list(all.iter().map(|p| url_value(Some(p))).collect())
    }

    #[ljos(invokable, name = "findExecutable")]
    fn find_executable(cx: &Cx, name: Value, paths: Value) -> Value {
        let paths: Vec<PathBuf> = match &paths {
            Value::List(l) => l
                .iter()
                .filter_map(|v| url_path(&v.to_js_string()))
                .collect(),
            _ => Vec::new(),
        };
        let name = name.to_js_string().to_string();
        let found = with_env(cx, |env, _, _| find_executable(env, &name, &paths));
        url_value(found.as_deref())
    }

    #[ljos(invokable)]
    fn locate(cx: &Cx, which: Value, name: Value, options: Value) -> Value {
        url_value(
            locate_in(cx, &which, &name, &options, false)
                .first()
                .map(PathBuf::as_path),
        )
    }

    #[ljos(invokable, name = "locateAll")]
    fn locate_all(cx: &Cx, which: Value, name: Value, options: Value) -> Value {
        let found = locate_in(cx, &which, &name, &options, true);
        Value::list(found.iter().map(|p| url_value(Some(p))).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user() -> PathEnv {
        PathEnv::sandbox("/home/user", "/nowhere")
    }

    #[test]
    fn an_application_with_directories_of_its_own_writes_nowhere_else() {
        let files = Path::new("/data/user/0/dev.ljos.app/files");
        let cache = Path::new("/data/user/0/dev.ljos.app/cache");
        let env = PathEnv::application(files, cache);
        for (location, name, _) in LOCATIONS {
            let at = location.writable(&env, "Org", "App");
            assert!(
                at.starts_with(files) || at.starts_with(cache),
                "{name} is {}",
                at.display()
            );
            for dir in location.all(&env, "Org", "App") {
                assert!(
                    dir.starts_with(files) || dir.starts_with(cache),
                    "{name} looks in {}",
                    dir.display()
                );
            }
        }
        // Qt's table for Android: the system's directories are the
        // application's already, so none takes its name below it.
        let w = |l: Location| l.writable(&env, "Org", "App");
        assert_eq!(w(Location::AppData), files);
        assert_eq!(w(Location::AppLocalData), files);
        assert_eq!(w(Location::Home), files);
        assert_eq!(w(Location::Cache), cache);
        assert_eq!(w(Location::GenericCache), cache);
        assert_eq!(w(Location::AppConfig), files.join("settings"));
        assert_eq!(w(Location::Config), files.join("settings"));
        assert_eq!(w(Location::State), files.join("state"));
        assert_eq!(Location::AppData.all(&env, "Org", "App"), [files]);
    }

    #[test]
    fn the_xdg_fallbacks_are_under_the_home() {
        let env = user();
        let w = |l: Location| l.writable(&env, "Org", "App");
        assert_eq!(w(Location::GenericConfig), Path::new("/home/user/.config"));
        assert_eq!(
            w(Location::AppConfig),
            Path::new("/home/user/.config/Org/App")
        );
        assert_eq!(w(Location::Cache), Path::new("/home/user/.cache/Org/App"));
        assert_eq!(
            w(Location::GenericState),
            Path::new("/home/user/.local/state")
        );
        assert_eq!(w(Location::Desktop), Path::new("/home/user/Desktop"));
        assert_eq!(w(Location::Templates), Path::new("/home/user/Templates"));
        assert_eq!(w(Location::PublicShare), Path::new("/home/user/Public"));
        assert_eq!(w(Location::Movies), Path::new("/home/user/Videos"));
        assert_eq!(w(Location::Temp), Path::new("/tmp"));
    }

    #[test]
    fn a_user_directory_in_the_environment_is_not_read() {
        let mut env = user();
        env.vars
            .insert("XDG_DESKTOP_DIR".into(), "/elsewhere".into());
        assert_eq!(
            Location::Desktop.writable(&env, "", ""),
            Path::new("/home/user/Desktop")
        );
    }

    #[test]
    fn on_macos_the_directories_are_in_the_library() {
        let mut env = user();
        env.library = true;
        env.vars.insert("XDG_CONFIG_HOME".into(), "/ignored".into());
        let w = |l: Location| l.writable(&env, "Org", "App");
        assert_eq!(
            w(Location::AppData),
            Path::new("/home/user/Library/Application Support/Org/App")
        );
        assert_eq!(
            w(Location::Cache),
            Path::new("/home/user/Library/Caches/Org/App")
        );
        assert_eq!(
            w(Location::AppConfig),
            Path::new("/home/user/Library/Preferences/Org/App")
        );
        assert_eq!(
            w(Location::State),
            Path::new("/home/user/Library/Preferences/Org/App/State")
        );
        assert_eq!(
            w(Location::GenericState),
            Path::new("/home/user/Library/Preferences/State")
        );
        assert_eq!(w(Location::Movies), Path::new("/home/user/Movies"));
        assert_eq!(
            Location::Cache.all(&env, "", "App"),
            vec![
                PathBuf::from("/home/user/Library/Caches/App"),
                "/Library/Caches/App".into()
            ]
        );
    }

    #[test]
    fn a_variable_moves_a_directory() {
        let mut env = user();
        env.vars.insert("XDG_CONFIG_HOME".into(), "/cfg".into());
        env.vars
            .insert("XDG_CONFIG_DIRS".into(), "/a:relative:/b".into());
        assert_eq!(
            Location::Config.all(&env, "", "App"),
            vec![PathBuf::from("/cfg"), "/a".into(), "/b".into()]
        );
    }

    #[test]
    fn sandbox_paths_are_checked_before_access() {
        let temp = tempfile::tempdir().unwrap();
        let env = PathEnv::sandbox("/home/user", temp.path());
        std::fs::create_dir(temp.path().join("docs")).unwrap();
        std::fs::write(temp.path().join("docs/existing.txt"), "inside").unwrap();
        for path in [
            "docs/existing.txt",
            "/docs/existing.txt",
            "docs/new.txt",
            "docs//new.txt",
        ] {
            let real = env.real(Path::new(path)).unwrap();
            assert!(real.starts_with(temp.path().canonicalize().unwrap()));
        }
        assert_eq!(
            std::fs::read_to_string(env.real(Path::new("docs/existing.txt")).unwrap()).unwrap(),
            "inside"
        );
        let new = env.real(Path::new("docs/new.txt")).unwrap();
        std::fs::write(&new, "new").unwrap();
        assert_eq!(std::fs::read_to_string(new).unwrap(), "new");
        for path in [
            "../outside",
            "/../outside",
            "a//../../outside",
            "//host/share",
            "C:/outside",
            "C:outside",
            "/C:/outside",
            r"\\host\share",
            r"\outside",
            r"a\..\outside",
            r"\\?\C:\outside",
        ] {
            assert_eq!(
                env.real(Path::new(path)).unwrap_err().kind(),
                std::io::ErrorKind::PermissionDenied,
                "{path}"
            );
        }
        let unrestricted = PathEnv::default();
        assert_eq!(
            unrestricted.real(Path::new("../outside")).unwrap(),
            Path::new("../outside")
        );
    }

    #[cfg(unix)]
    #[test]
    fn sandbox_rejects_symlinked_targets_and_parents_outside_root() {
        use std::os::unix::fs::symlink;
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("root");
        let outside = temp.path().join("root-outside");
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir(&outside).unwrap();
        std::fs::write(outside.join("secret"), "outside").unwrap();
        symlink(&outside, root.join("link")).unwrap();
        symlink(outside.join("secret"), root.join("file")).unwrap();
        symlink(outside.join("missing"), root.join("dangling")).unwrap();
        let env = PathEnv::sandbox("/home/user", &root);
        for path in ["link/secret", "link/new", "link/missing/new", "file"] {
            assert_eq!(
                env.real(Path::new(path)).unwrap_err().kind(),
                std::io::ErrorKind::PermissionDenied
            );
        }
        assert!(env.real(Path::new("dangling")).is_err());
        symlink(&root, temp.path().join("root-link")).unwrap();
        let env = PathEnv::sandbox("/home/user", temp.path().join("root-link"));
        assert_eq!(
            env.real(Path::new("new")).unwrap(),
            root.canonicalize().unwrap().join("new")
        );
        assert_eq!(
            std::fs::read_to_string(outside.join("secret")).unwrap(),
            "outside"
        );
        assert!(!outside.join("new").exists());
    }

    fn process(home: &str, vars: &[(&str, &str)]) -> PathEnv {
        PathEnv {
            home: home.into(),
            vars: vars
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            root: None,
            library: false,
            own: false,
        }
    }

    #[test]
    fn a_test_never_writes_in_the_users_home() {
        let real = process("/home/user", &[("XDG_DATA_HOME", "/home/user/data")]);
        let env = real.clone().guarded(None, true, Path::new("/scratch"));
        assert_eq!(env.home, Path::new("/scratch/ljos-home"));
        assert_eq!(
            env.data_home(),
            Path::new("/scratch/ljos-home/.local/share")
        );
        assert!(!env.data_home().starts_with("/home/user"));
    }

    #[test]
    fn a_harness_names_the_home_nothing_may_write_in() {
        let guard = Some(Path::new("/home/user"));
        let temp = Path::new("/scratch");
        // The harness moved every directory: nothing changes.
        let moved = process(
            "/home/user/dev/target/cua/home",
            &[("XDG_DATA_HOME", "/home/user/dev/target/cua/data")],
        );
        assert_eq!(moved.clone().guarded(guard, false, temp), moved);
        // A relative variable is ignored, and its fallback is the home's.
        let leaked = process("/home/user", &[("XDG_DATA_HOME", "xdg/data")]);
        let env = leaked.guarded(guard, false, temp);
        assert_eq!(
            env.data_home(),
            Path::new("/scratch/ljos-home/.local/share")
        );
        // An application run by hand keeps the user's directories.
        let user = process("/home/user", &[]);
        assert_eq!(user.clone().guarded(None, false, temp), user);
        // On macOS the home's Library is guarded.
        let mut mac = process("/home/user", &[]);
        mac.library = true;
        let env = mac.guarded(guard, false, temp);
        assert_eq!(
            env.state_home(),
            Path::new("/scratch/ljos-home/Library/Preferences/State")
        );
    }

    #[test]
    fn display_names_are_qts() {
        assert_eq!(Location::Temp.display_name(), "Temporary Directory");
        assert_eq!(Location::from_qt(16), Some(Location::GenericConfig));
        assert_eq!(Location::from_qt(23), None);
        assert_eq!(Location::from_qt(-1), None);
    }
}
