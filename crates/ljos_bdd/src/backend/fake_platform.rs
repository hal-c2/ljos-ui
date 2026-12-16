//! The fake platform: the system a scenario's application runs on when it
//! runs in the runner's own process. It has a directory of its own for
//! every file the application reads or writes, dialogs the scenario
//! answers as the user, a system that asks for permissions when the
//! scenario says so, sensors and a position that read what the scenario
//! says, a badge on the application's icon, and an opener that only notes
//! the URLs. Nothing reaches the real
//! home directory, dialogs, devices or browser.
//!
//! It is a fixture of its own, apart from any backend: a backend gives it
//! to an engine with [`FakePlatform::install`] and answers the platform
//! steps from it.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use ljos_engine::Engine;
use ljos_platform::{
    BadgeService, DialogReply, FakeDialogs, FakePermissions, FakeSensors, HttpFetcher, Measurement,
    PathEnv, Permission, PermissionService, PermissionStatus, Platform, RecordedDragOut,
    RecordedUrls, SensorKind,
};
use ljos_positioning::{FixedPosition, GeoCoordinate, PositionFix};

use super::{BackendError, Result, SystemDialogAnswer};

/// The user's home, as the application sees it.
pub const HOME: &str = "/home/user";

/// The frames a second of the speaker a scenario listens to: not 48 kHz,
/// so that what is played there is resampled as on most machines.
const SPEAKER_RATE: u32 = 44_100;

/// The system of one scenario. Each scenario has a new one.
#[derive(Default)]
pub struct FakePlatform {
    /// The root of the scenario's file system; `/` of the application is
    /// here. Made when first needed, removed with the scenario.
    root: Option<tempfile::TempDir>,
    dialogs: FakeDialogs,
    /// A system that asks the user, when the scenario says so; otherwise
    /// nothing guards anything, as on desktop Linux.
    permissions: Option<FakePermissions>,
    /// What the application asked the system to open; nothing is opened.
    opened: RecordedUrls,
    /// The device's sensors, which read what the scenario says; none
    /// unless it says so, as on a desktop.
    sensors: FakeSensors,
    /// Where the system is; no position service unless the scenario says.
    position: Option<FixedPosition>,
    /// A window system that carries drags out of the window, when the
    /// scenario says so; it carries none to anywhere.
    drag_out: Option<RecordedDragOut>,
    /// The system `Qt.platform.os` names, when the scenario says another
    /// than the one the runner was built for.
    os: Option<String>,
    /// How much of the window's top a title bar drawn over it covers,
    /// when the scenario says so.
    title_bar: Option<f64>,
    /// The system's menu bar, which says the system has one when the
    /// scenario says so.
    menu_bar: ljos_platform::RecordedMenuBar,
    /// The system's toolbars, which say the system has them when the
    /// scenario says so.
    toolbars: ljos_platform::RecordedToolbars,
    /// The count the system shows on the application's icon.
    badge: Rc<Cell<u32>>,
    /// The count the application sets as it starts, when the scenario
    /// says one.
    badge_at_start: Option<u32>,
    /// The system's cameras, which capture what the scenario says; none
    /// unless it says so, and never the machine's own.
    cameras: ljos_media::FakeCameras,
    /// The system's microphones, each hearing the tone the scenario says;
    /// none unless it says so, and never the machine's own.
    microphones: ljos_media::FakeMicrophones,
    /// The system has Ljós's fake devices (`--fake-media-devices`) in
    /// place of the scenario's cameras and microphones.
    fake_devices: bool,
    /// The system's speaker, which the scenario listens to, when it says
    /// so; otherwise sound goes nowhere.
    speaker: Option<Option<ljos_media::FakeSpeaker>>,
    /// The variables the application's environment has, besides the home
    /// it is given: none, unless the scenario says.
    vars: Vec<(String, String)>,
}

/// The system's badge on the application's icon. A system that asks
/// before it shows notifications shows no count until they are granted,
/// and says nothing of the count it drops, as Android does with a
/// notification's number. Taking a count away needs no permission.
#[derive(Debug)]
struct GatedBadge {
    shown: Rc<Cell<u32>>,
    asking: Option<FakePermissions>,
}

impl BadgeService for GatedBadge {
    fn show(&self, count: u32) {
        let may = self
            .asking
            .as_ref()
            .is_none_or(|p| p.status(Permission::Notifications) == PermissionStatus::Granted);
        if may || count == 0 {
            self.shown.set(count);
        }
    }
}

impl std::fmt::Debug for FakePlatform {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakePlatform")
            .field("root", &self.root.as_ref().map(tempfile::TempDir::path))
            .field("asks_permissions", &self.permissions.is_some())
            .field("has_position", &self.position.is_some())
            .finish_non_exhaustive()
    }
}

impl FakePlatform {
    fn root(&mut self) -> Result<PathBuf> {
        if self.root.is_none() {
            let dir = tempfile::Builder::new()
                .prefix("ljos-bdd-")
                .tempdir()
                .map_err(|e| failed(format!("no directory for the scenario's files: {e}")))?;
            self.root = Some(dir);
        }
        Ok(self
            .root
            .as_ref()
            .map(|d| d.path().to_path_buf())
            .unwrap_or_default())
    }

    /// Where the application's `/name` is.
    fn path(&mut self, name: &str) -> Result<PathBuf> {
        Ok(self.root()?.join(name.trim_start_matches('/')))
    }

    /// Gives the engine the scenario's file system, dialogs and network. Answers
    /// wait until time passes or the user acts, as on a slow system.
    pub fn install(&mut self, engine: &Engine) -> Result<()> {
        let platform = Platform::of(engine);
        let mut env = PathEnv::sandbox(HOME, self.root()?);
        env.vars.extend(self.vars.iter().cloned());
        platform.set_env(env);
        platform.set_dialogs(Rc::new(self.dialogs.clone()));
        platform.set_open_url(Rc::new(self.opened.clone()));
        platform.set_sensors(Rc::new(self.sensors.clone()));
        if let Some(position) = &self.position {
            ljos_positioning::set_service(engine, Rc::new(position.clone()));
        }
        if self.fake_devices {
            // What `ljos run --fake-media-devices` puts in, by the same
            // call: the scenario's steps then reach the fakes.
            (self.cameras, self.microphones) = ljos_media::use_fake_devices(engine);
        } else {
            ljos_media::set_cameras(engine, Rc::new(self.cameras.clone()));
            ljos_media::set_microphones(engine, Rc::new(self.microphones.clone()));
        }
        if let Some(speaker) = &mut self.speaker {
            *speaker = Some(ljos_media::use_fake_speaker(engine, SPEAKER_RATE, 2));
        }
        // A real network, as Qt has: a scenario reaches its own web server
        // on the loopback interface, and nothing else it names answers.
        platform.set_fetcher(Arc::new(HttpFetcher::new()));
        if let Some(asking) = &self.permissions {
            platform.set_permissions(Rc::new(asking.clone()));
        }
        platform.set_badge(Rc::new(GatedBadge {
            shown: Rc::clone(&self.badge),
            asking: self.permissions.clone(),
        }));
        if let Some(count) = self.badge_at_start {
            platform.set_badge_number(count);
        }
        self.install_drag_out(engine);
        if let Some(os) = &self.os {
            ljos_platform::set_os(engine, os);
        }
        if let Some(height) = self.title_bar {
            ljos_quick::set_safe_area_insets(engine, 0.0, height, 0.0, 0.0);
        }
        platform.set_menu_bar(Rc::new(self.menu_bar.clone()));
        platform.set_toolbars(Rc::new(self.toolbars.clone()));
        platform.set_held(true);
        Ok(())
    }

    /// The device has the sensor `name`, which reads nothing yet.
    pub fn add_sensor(&self, name: &str) -> Result<()> {
        self.sensors.add(sensor_named(name)?);
        Ok(())
    }

    /// The sensor `name` reads `values` at `timestamp`.
    pub fn sensor_reads(&self, name: &str, timestamp: u64, values: &[f64]) -> Result<()> {
        let kind = sensor_named(name)?;
        // A sensor that is not running is given nothing, as a device's
        // driver gives nothing to who does not listen.
        self.sensors.feed(kind, Measurement::new(timestamp, values));
        Ok(())
    }

    /// The system has the camera `name`; the first is the default.
    pub fn add_camera(&self, name: &str) {
        self.cameras.add(name);
    }

    /// The camera `name` captures a `width` by `height` picture of one
    /// colour; only a started camera is given it.
    pub fn camera_captures(&self, name: &str, width: u32, height: u32) -> Result<()> {
        let pixels = [0x20, 0x80, 0xe0, 0xff].repeat((width * height) as usize);
        let frame = ljos_media::VideoFrame::rgba(width, height, pixels).map_err(failed)?;
        if self.cameras.capture(name, &frame) {
            Ok(())
        } else {
            Err(failed(format!("the system has no camera {name:?}")))
        }
    }

    /// The camera `name` is taken away while the system runs.
    pub fn camera_disconnected(&self, name: &str) -> Result<()> {
        if self.cameras.disconnect(name) {
            Ok(())
        } else {
            Err(failed(format!("the system has no camera {name:?}")))
        }
    }

    /// The system has the microphone `name`, hearing a tone of `hertz`
    /// peaking at `level`; the first is the default.
    pub fn add_microphone(&self, name: &str, hertz: f64, level: f32) {
        self.microphones.add(name, hertz, level);
    }

    /// The microphone `name` is taken away while the system runs.
    pub fn microphone_disconnected(&self, name: &str) -> Result<()> {
        if self.microphones.disconnect(name) {
            Ok(())
        } else {
            Err(failed(format!("the system has no microphone {name:?}")))
        }
    }

    /// The system has Ljós's fake cameras and microphones, and none of
    /// the scenario's.
    pub fn use_fake_devices(&mut self) {
        self.fake_devices = true;
    }

    /// The system has a speaker the scenario listens to.
    pub fn add_speaker(&mut self) {
        self.speaker = Some(None);
    }

    /// What the speaker has played since it was last asked: its rate and
    /// its first channel.
    pub fn speaker_played(&self) -> Result<(u32, Vec<f32>)> {
        let Some(Some(speaker)) = &self.speaker else {
            return Err(failed("the system has no speaker the scenario listens to"));
        };
        let channels = speaker.channels();
        let first = speaker.drain().into_iter().step_by(channels).collect();
        Ok((speaker.rate(), first))
    }

    /// The microphones capturing now, once for each capture.
    pub fn microphones_capturing(&self) -> Vec<String> {
        self.microphones.capturing()
    }

    /// The system is at the position given, and has a position service.
    pub fn system_position(&mut self, latitude: f64, longitude: f64, altitude: f64) {
        let fix = PositionFix::at(GeoCoordinate::new(latitude, longitude, altitude));
        self.position = Some(FixedPosition::new(fix));
    }

    /// The system moves to the position given.
    pub fn position_moves(&self, latitude: f64, longitude: f64, altitude: f64) -> Result<()> {
        let Some(position) = &self.position else {
            return Err(failed("say where the system is before it moves"));
        };
        position.move_to(PositionFix::at(GeoCoordinate::new(
            latitude, longitude, altitude,
        )));
        Ok(())
    }

    /// The application sets its badge to `count` as it starts.
    pub fn badge_at_start(&mut self, count: u32) {
        self.badge_at_start = Some(count);
    }

    /// The count the system shows on the application's icon; 0 for none.
    pub fn badge_shown(&self) -> u32 {
        self.badge.get()
    }

    /// The URLs the application asked the system to open, in order.
    pub fn opened_urls(&self) -> Vec<String> {
        self.opened.urls()
    }

    /// The window system carries drags out of the window, for an engine
    /// made from now on; [`FakePlatform::install_drag_out`] gives it to
    /// one made already.
    pub fn carry_drags_out(&mut self) -> RecordedDragOut {
        self.drag_out
            .get_or_insert_with(RecordedDragOut::default)
            .clone()
    }

    pub fn install_drag_out(&self, engine: &Engine) {
        if let Some(out) = &self.drag_out {
            Platform::of(engine).set_drag_out(Some(Rc::new(out.clone())));
        }
    }

    /// The drags out of the window, when the window system carries them.
    pub fn drag_out(&self) -> Option<&RecordedDragOut> {
        self.drag_out.as_ref()
    }

    /// The system's dialogs cannot be closed by the application.
    pub fn dialogs_stay(&self) {
        self.dialogs.cannot_close();
    }

    /// The system `Qt.platform.os` names.
    pub fn set_os(&mut self, os: &str) {
        self.os = Some(os.to_owned());
    }

    /// A title bar covers the top `height` logical pixels of the window.
    pub fn set_title_bar(&mut self, height: f64) {
        self.title_bar = Some(height);
    }

    /// The system has a menu bar of its own.
    pub fn system_menu_bar(&mut self) {
        self.menu_bar = ljos_platform::RecordedMenuBar::native();
    }

    /// The menu bar the system shows last.
    pub fn system_menu_bar_shown(&self) -> Option<ljos_platform::SystemBar> {
        self.menu_bar.shown()
    }

    /// The system has toolbars of its own.
    pub fn system_toolbars(&mut self) {
        self.toolbars = ljos_platform::RecordedToolbars::native();
    }

    /// The toolbars the system shows, by window.
    pub fn system_toolbars_shown(&self) -> Vec<ljos_platform::SystemToolbar> {
        self.toolbars.all().into_iter().map(|(_, t)| t).collect()
    }

    /// The system asks the user before it grants a permission.
    pub fn permissions_ask(&mut self) {
        self.permissions
            .get_or_insert_with(FakePermissions::default);
    }

    /// The permissions the system has asked the user for, in order.
    pub fn permission_requests(&self) -> Vec<String> {
        self.permissions
            .as_ref()
            .map(|p| p.asked().into_iter().map(str::to_owned).collect())
            .unwrap_or_default()
    }

    /// The user answers the system's request for `name`.
    pub fn answer_permission(&self, name: &str, granted: bool) -> Result<()> {
        if self
            .permissions
            .as_ref()
            .is_some_and(|p| p.answer(name, granted))
        {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the system asks the user for no {name:?} permission"
            )))
        }
    }

    /// Writes `text` to the application's `name`, each line trimmed.
    pub fn write(&mut self, name: &str, text: &str) -> Result<()> {
        let path = self.path(name)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(failed)?;
        }
        // A doc string keeps the scenario's indentation.
        let text: String = text.lines().map(|l| format!("{}\n", l.trim())).collect();
        std::fs::write(&path, text).map_err(failed)
    }

    /// The application starts with `name` set to `value` in its
    /// environment.
    pub fn set_var(&mut self, name: &str, value: &str) {
        self.vars.push((name.to_owned(), value.to_owned()));
    }

    /// Copies the runner's folder `from`, and all in it, to the
    /// application's folder `at`.
    pub fn copy_folder(&mut self, at: &str, from: &Path) -> Result<()> {
        let to = self.path(at)?;
        copy_tree(from, &to)
    }

    /// The text of the application's `name`, if it is there.
    pub fn read(&mut self, name: &str) -> Result<Option<String>> {
        let path = self.path(name)?;
        read_if_there(&path)
    }

    /// How many bytes the file `name` holds; `None` when there is none.
    pub fn size(&mut self, name: &str) -> Result<Option<u64>> {
        match std::fs::metadata(self.path(name)?) {
            Ok(meta) if meta.is_file() => Ok(Some(meta.len())),
            Ok(_) => Err(failed(format!("{name} is not a file"))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(failed(e)),
        }
    }

    /// The system's dialogs shown so far: their kind and their title.
    pub fn shown(&self) -> Vec<(String, String)> {
        self.dialogs
            .shown()
            .into_iter()
            .map(|(kind, title)| (kind.describe().to_owned(), title))
            .collect()
    }

    /// What was chosen in the answers given back to the system as heard by
    /// no dialog.
    pub fn unheard(&self) -> Vec<String> {
        self.dialogs
            .unheard()
            .into_iter()
            .flat_map(|reply| match reply {
                DialogReply::Files(paths) => {
                    paths.iter().map(|p| p.display().to_string()).collect()
                }
                DialogReply::Documents(urls) => urls,
                DialogReply::Button(_) | DialogReply::Dismissed => Vec::new(),
            })
            .collect()
    }

    /// The user answers the system's dialog that is open.
    pub fn answer(&mut self, answer: SystemDialogAnswer) -> Result<()> {
        let answered = match &answer {
            SystemDialogAnswer::Choose(paths) => self
                .dialogs
                .choose(paths.iter().map(PathBuf::from).collect()),
            SystemDialogAnswer::Button(text) => self.dialogs.answer(text),
            SystemDialogAnswer::Dismiss => self.dialogs.dismiss(),
        };
        if answered {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the system shows no dialog to answer with {answer:?}"
            )))
        }
    }
}

/// Everything the settings writer was given is on disk.
pub fn settle_writes(_engine: &Engine) {
    ljos_platform::flush_writes();
}

fn failed(e: impl std::fmt::Display) -> BackendError {
    BackendError::Failed(e.to_string())
}

fn sensor_named(name: &str) -> Result<SensorKind> {
    SensorKind::named(name).ok_or_else(|| {
        let known: Vec<_> = SensorKind::ALL.iter().map(|k| k.describe()).collect();
        failed(format!("no sensor is called {name:?}; there are {known:?}"))
    })
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    let entries =
        std::fs::read_dir(from).map_err(|e| failed(format!("{}: {e}", from.display())))?;
    std::fs::create_dir_all(to).map_err(failed)?;
    for entry in entries {
        let entry = entry.map_err(failed)?;
        let (path, dest) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type().map_err(failed)?.is_dir() {
            copy_tree(&path, &dest)?;
        } else {
            std::fs::copy(&path, &dest).map_err(|e| failed(format!("{}: {e}", path.display())))?;
        }
    }
    Ok(())
}

fn read_if_there(path: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(failed(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_written_and_read_in_a_directory_of_their_own() {
        let mut platform = FakePlatform::default();
        assert_eq!(platform.read("/notes.txt").unwrap(), None);
        platform
            .write("/home/user/notes.txt", "  first\n    second")
            .unwrap();
        assert_eq!(
            platform.read("/home/user/notes.txt").unwrap().as_deref(),
            Some("first\nsecond\n")
        );
        let root = platform.root().unwrap();
        assert!(root.join("home/user/notes.txt").is_file());
        assert_ne!(root, Path::new("/"));
    }

    #[test]
    fn a_folder_is_copied_with_all_in_it() {
        let from = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(from.path().join("a/b")).unwrap();
        std::fs::write(from.path().join("a/b/c.txt"), "deep").unwrap();
        std::fs::write(from.path().join("top.txt"), "top").unwrap();
        let mut platform = FakePlatform::default();
        platform.copy_folder("/opt/x", from.path()).unwrap();
        assert_eq!(
            platform.read("/opt/x/top.txt").unwrap().as_deref(),
            Some("top")
        );
        assert_eq!(
            platform.read("/opt/x/a/b/c.txt").unwrap().as_deref(),
            Some("deep")
        );
        assert!(
            platform
                .copy_folder("/opt/y", &from.path().join("none"))
                .is_err()
        );
    }

    #[test]
    fn nothing_asks_for_permission_until_the_scenario_says_so() {
        let mut platform = FakePlatform::default();
        assert!(platform.permission_requests().is_empty());
        assert!(platform.answer_permission("camera", true).is_err());
        platform.permissions_ask();
        assert!(platform.permission_requests().is_empty());
        assert!(platform.answer_permission("camera", true).is_err());
    }

    #[test]
    fn a_badge_waits_for_the_permission_to_show_notifications() {
        // Granting it is the feature's: an answer is only made by a request
        // from QML.
        let shown = Rc::new(Cell::new(2));
        let badge = GatedBadge {
            shown: Rc::clone(&shown),
            asking: Some(FakePermissions::default()),
        };
        badge.show(3);
        assert_eq!(shown.get(), 2);
        badge.show(0);
        assert_eq!(shown.get(), 0);
    }

    #[test]
    fn a_badge_shows_at_once_where_nothing_asks() {
        let shown = Rc::new(Cell::new(0));
        let badge = GatedBadge {
            shown: Rc::clone(&shown),
            asking: None,
        };
        badge.show(5);
        assert_eq!(shown.get(), 5);
    }

    #[test]
    fn no_dialog_means_nothing_to_answer() {
        let mut platform = FakePlatform::default();
        assert!(platform.shown().is_empty());
        assert!(platform.answer(SystemDialogAnswer::Dismiss).is_err());
    }

    #[test]
    fn a_position_moves_only_once_there_is_one() {
        let mut platform = FakePlatform::default();
        assert!(platform.position_moves(1.0, 2.0, 0.0).is_err());
        platform.system_position(64.1, -21.9, 10.0);
        platform.position_moves(64.2, -21.8, 12.0).unwrap();
    }

    #[test]
    fn sensors_are_known_by_name() {
        let platform = FakePlatform::default();
        assert!(platform.add_sensor("no such sensor").is_err());
        let name = SensorKind::ALL[0].describe();
        platform.add_sensor(name).unwrap();
        platform.sensor_reads(name, 1, &[0.5]).unwrap();
    }

    #[test]
    fn nothing_is_opened_until_the_application_asks() {
        assert!(FakePlatform::default().opened_urls().is_empty());
    }
}
