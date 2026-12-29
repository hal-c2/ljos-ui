//! The services of the system an application runs on, each behind a trait
//! with an in-process stand-in, and the QML modules built on them:
//!
//! - the clipboard ([`ClipboardService`]): text, HTML, an image and the
//!   primary selection;
//! - the system's dialogs ([`DialogService`]) and `QtQuick.Dialogs`, which
//!   draws with QtQuick.Controls what the system does not show;
//! - `QtCore`: `Settings`, kept in a file a thread of its own writes, and
//!   `StandardPaths`;
//! - remote resources ([`Fetcher`]), fetched off the Engine thread;
//! - drags from other applications ([`ExternalDrag`]);
//! - the permissions of `QtCore` ([`PermissionService`]): `CameraPermission`
//!   and the rest, and `Ljos.Platform`'s `NotificationPermission`;
//! - opening a URL in the user's application for it ([`OpenUrlService`],
//!   `Qt.openUrlExternally`);
//! - the application's badge, a count on its icon ([`BadgeService`],
//!   `QGuiApplication::setBadgeNumber`);
//! - the system's menu bar ([`MenuBarService`]), where a `MenuBar` is shown
//!   on macOS;
//! - the system's toolbars ([`ToolbarService`]), where a `ToolBar` that
//!   asks for it is shown in its window's title bar on macOS;
//! - `QtSensors`: the device's accelerometer and other motion and
//!   environment sensors, read through a [`SensorService`];
//! - `QtQml`'s `WorkerScript` and `Ljos.Core`'s `Worker`, a script on a
//!   thread of its own (`ljos_worker`), whose answers come through the
//!   inbox below; the `worker` feature, which a build without leaves out,
//!   saying so to a file that makes one;
//! - what a part has left to do when the application has ended ([`at_end`]);
//! - what the application waits on as it starts, off its Engine thread
//!   ([`StartupWaits`]), for an inspector to tell it has not settled;
//! - `Qt.platform`.
//!
//! Answers from other threads come back through one bounded inbox that the
//! scene drains at the start of a frame ([`Platform::deliver`]); nothing
//! here polls. A host with a desktop turns on the `native` feature and
//! installs [`native::SystemClipboard`], [`native::SystemDialogs`] and
//! [`native::SystemOpener`]; a
//! host with a network turns on `http` and installs `HttpFetcher`; one
//! built without it ([`NetworkLeftOut`]) says how to build it in.

#[cfg(target_os = "android")]
pub mod android;
pub mod android_documents;
pub mod android_permissions;
mod at_end;
mod badge;
mod clipboard;
mod dialogs;
mod drop;
pub mod drop_systems;
mod fakes;
mod fetch;
mod file_access;
#[cfg(feature = "http")]
mod http;
mod icon;
#[cfg(target_os = "ios")]
pub mod ios;
mod library;
mod lifecycle;
mod live;
mod menu_bar;
mod network;

use library::DialogLibrary;
#[cfg(feature = "native")]
pub mod native;
mod open_url;
mod paths;
mod permissions;
mod platform;
pub mod registration;
mod sensors;
mod settings;
mod startup;
mod toolbar;
mod web_fetch;
mod window_handle;
#[cfg(feature = "worker")]
mod worker;
#[cfg(feature = "worker")]
mod worker_script;
mod workers_left_out;
mod xhr;
mod xml_dom;

use ljos_engine::{Engine, LogLevel, Value, Version};

pub use at_end::{at_end, end};
pub use badge::{BadgeService, RecordedBadge};
pub use clipboard::{
    ClipboardError, ClipboardImage, ClipboardMode, ClipboardService, MemoryClipboard,
};
pub use dialogs::{
    AbstractDialog, CANCEL, ColorDialog, DialogAnswer, DialogKind, DialogReply, DialogRequest,
    DialogService, FileDialog, FolderDialog, FontDialog, MessageDialog, NO, NameFilter,
    NoSystemDialogs, OK, STANDARD_BUTTONS, YES, button_named, button_role, role, system_buttons,
};
pub use drop::{
    DragActions, DragData, DragOutDone, DragOutService, DropAction, DropActions, ExternalDrag,
    OutgoingDrag, RecordedDragOut, external_drag, uri_list,
};
pub use fakes::FakeDialogs;
pub use fetch::{
    Cancel, FetchError, Fetcher, Incoming, Method, NetworkLeftOut, NoNetwork, Request, Response,
    is_remote, reason_phrase,
};
pub use file_access::{FileAccess, FileGrants, FileScope};
#[cfg(feature = "http")]
pub use http::HttpFetcher;
pub use icon::{Icon, IconError};
pub use lifecycle::{is_started, on_lifecycle, set_started};
pub use live::{LiveSource, has_live_sources, let_live_sources_run, live_source};
pub use menu_bar::{
    KeyEquivalent, MenuBarService, MenuRole, RecordedMenuBar, StandardAction, SystemBar,
    SystemEntry, SystemItem, SystemMenu,
};
pub use network::{
    NetworkInformation, NetworkStatus, Reachability, TransportMedium, network_status,
    report_network_status, set_network_monitor,
};
pub use open_url::{OpenUrl, OpenUrlService, RecordedUrls};
pub use paths::{
    GUARD_HOME_VAR, Location, PathEnv, StandardPaths, encoded_url, file_url, url_path,
};
pub use permissions::{
    BluetoothPermission, CalendarPermission, CameraPermission, ContactsPermission, FakePermissions,
    LocationPermission, MicrophonePermission, NotificationPermission, Permission, PermissionAnswer,
    PermissionService, PermissionStatus, UngatedPermissions,
};
pub use platform::{
    BUSY_WAIT, CATEGORY, Job, Laid, LaidFile, Nudge, Opener, Overlay, Platform, Post, Promise,
    Reply, RequestId, mounted, program_name,
};
pub use raw_window_handle;
pub use sensors::{
    Accelerometer, AccelerometerReading, AmbientLightReading, AmbientLightSensor, Compass,
    CompassReading, FakeSensors, Gyroscope, GyroscopeReading, Magnetometer, MagnetometerReading,
    Measurement, NoSensors, OrientationReading, OrientationSensor, PressureReading, PressureSensor,
    Sensor, SensorKind, SensorReading, SensorRequest, SensorService, SensorSink,
};
pub use settings::{Settings, flush_writes, keep, kept, write_kept};
pub use startup::{StartupWait, StartupWaits};
pub use toolbar::{
    RecordedToolbars, SystemToolbar, ToolbarEntry, ToolbarItem, ToolbarService, ToolbarStyle,
};
pub use window_handle::NativeWindow;
/// Whether this build has the workers (the `worker` feature): with them
/// `WorkerScript` and `Ljos.Core`'s `Worker` are registered, and without
/// them a file that makes one is told how to build them in.
pub const WORKERS: bool = cfg!(feature = "worker");

#[cfg(feature = "worker")]
pub use worker::Worker;
#[cfg(feature = "worker")]
pub use worker_script::{
    WorkerInfo, WorkerScript, has_workers, let_workers_run, let_workers_run_until, panic_worker,
    recorded_workers, running_workers, set_retiring_grace, set_worker_time_limit,
    set_workers_profiled, workers, workers_at_rest,
};
#[cfg(not(feature = "worker"))]
pub use workers_left_out::{
    has_workers, let_workers_run, let_workers_run_until, running_workers, workers_at_rest,
};

/// Registers `QtQuick.Dialogs`, `QtCore`, `Ljos.Platform`, `QtSensors`, `QtNetwork`'s
/// `NetworkInformation`, `QtQml`'s `WorkerScript`, `Ljos.Core`'s `Worker`, `Qt.platform`,
/// `Qt.openUrlExternally` and the `XMLHttpRequest` global: every part of [`registration`], in
/// its order. Without the `worker` feature `WorkerScript` and `Worker`
/// are not registered, and a file that makes one is told how to build them
/// in. Calling it again does nothing. The drawn dialogs are QtQuick.Controls,
/// so a host registers those too.
pub fn register(engine: &Engine) {
    for part in registration::ALL {
        engine.register_part(part);
    }
}

// What each part of `registration` registers.

fn register_dialogs(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtQuick.Dialogs" 6.0 => [
        FileDialog, FolderDialog, ColorDialog, FontDialog, MessageDialog,
    ]));
    let (library, undecoded) = DialogLibrary::embedded();
    let empty = library.is_empty();
    engine.add_component_library(library);
    for bad in undecoded {
        engine.log(
            LogLevel::Warning,
            CATEGORY,
            format!("the drawn dialogs: {bad}"),
        );
    }
    if empty {
        engine.log(
            LogLevel::Warning,
            CATEGORY,
            "QtQuick.Dialogs draws no dialogs: they were not compiled when ljos_platform was \
             built (its build script says why)",
        );
    }
}

fn register_core(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtCore" 6.0 => [Settings]));
    engine.register_singleton::<StandardPaths>("QtCore", Version::new(6, 0));
    // The permissions came with Qt 6.5.
    engine.register_module(ljos_engine::module!("QtCore" 6.5 => [
        CameraPermission, MicrophonePermission, LocationPermission, CalendarPermission,
        ContactsPermission, BluetoothPermission,
    ]));
    // QtCore has no permission for notifications; Ljós's own is of the
    // same shape (docs/DIALECT.md §4.1).
    engine.register_module(ljos_engine::module!("Ljos.Platform" 1.0 => [
        NotificationPermission,
    ]));
    // `Ljos.Platform` has QtCore's types under their own names, after
    // QtCore's: one type whichever module names it.
    engine.register_module(ljos_engine::module!("Ljos.Platform" 1.0 => [
        Settings, CameraPermission, MicrophonePermission, LocationPermission,
        CalendarPermission, ContactsPermission, BluetoothPermission,
    ]));
    engine.register_singleton::<StandardPaths>("Ljos.Platform", Version::new(1, 0));
}

fn register_globals(engine: &Engine) {
    open_url::register(engine);
    xhr::register(engine);
    web_fetch::register(engine);
    engine.on_js_started(install_platform);
}

/// Names the system `Qt.platform.os` says, as [`Platform::set_os`] does,
/// and shows it to scripts already running: a host that learns it late (a
/// test that sets up its scene after the engine has started) still has the
/// application see it.
pub fn set_os(engine: &Engine, name: &str) {
    Platform::of(engine).set_os(name);
    if engine.js_started() {
        install_platform(engine);
    }
}

fn install_platform(e: &Engine) {
    let platform = Platform::of(e);
    let installed = e.eval_js(INSTALL_PLATFORM).map(|install| {
        e.call_js(
            &install,
            &[
                Value::from(platform.os()),
                Value::from(platform.plugin_name()),
            ],
        )
    });
    if let Err(err) = installed {
        e.log(
            LogLevel::Warning,
            CATEGORY,
            format!("Qt.platform and Qt.PermissionStatus are not available: {err}"),
        );
    }
}

/// `Qt.platform.os`, as Qt names the systems.
pub fn os() -> &'static str {
    match std::env::consts::OS {
        "macos" => "osx",
        "linux" => "linux",
        "windows" => "windows",
        "android" => "android",
        "ios" => "ios",
        _ if cfg!(target_family = "wasm") => "wasm",
        _ => "unix",
    }
}

// The system and the plugin name are read when the first script runs: a host names its
// window system before it loads any QML. Configurable so that `set_os` can say it again
// once scripts run; the object itself stays frozen.
const INSTALL_PLATFORM: &str = r#"((os, pluginName) => {
  Object.defineProperty(Qt, "platform", {
    value: Object.freeze({ os: os, pluginName: pluginName }),
    enumerable: true,
    configurable: true,
  });
  // The keys alone (`Qt.Granted`) are the engine's; the scoped name is
  // the permissions' own.
  if (!("PermissionStatus" in Qt)) {
    Qt.PermissionStatus = Object.freeze({ Undetermined: 0, Granted: 1, Denied: 2 });
    // An enum, which no list of `Qt`'s names has.
    __ljos_unlisted("PermissionStatus");
  }
})"#;

/// Whether `obj` is a `T` or a type derived from it.
pub(crate) fn is_a<T: ljos_engine::LjosType>(
    engine: &ljos_engine::Engine,
    obj: ljos_engine::ObjectId,
) -> bool {
    engine.is::<T>(obj)
}

#[cfg(test)]
mod tests;
