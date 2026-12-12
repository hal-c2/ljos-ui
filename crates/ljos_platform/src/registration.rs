//! The parts the platform's modules are registered in
//! (docs/ARCHITECTURE.md §5.5): [`crate::register`] registers [`ALL`], in
//! this order, and a shaken build the ones its QML reaches.

use ljos_engine::Part;

/// `QtQuick.Dialogs`, and the drawn dialogs a dialog opens when the
/// platform has none of its own: QtQuick.Controls files the dialog makes
/// by key, which the build follows as it follows the program's.
pub static DIALOGS: Part = Part::new("platform::DIALOGS", super::register_dialogs).loads(&[
    "QtQuick/Dialogs/Ljos/ColorDialog",
    "QtQuick/Dialogs/Ljos/FileDialog",
    "QtQuick/Dialogs/Ljos/FontDialog",
    "QtQuick/Dialogs/Ljos/MessageDialog",
]);
/// `QtCore`'s `Settings`, `StandardPaths` and permissions, and
/// `Ljos.Platform`'s.
pub static CORE: Part = Part::new("platform::CORE", super::register_core);
/// `QtSensors`.
pub static SENSORS: Part = Part::new("platform::SENSORS", super::sensors::register);
/// `QtNetwork`'s `NetworkInformation`.
pub static NETWORK: Part = Part::new("platform::NETWORK", super::network::register);
/// `QtQml`'s `WorkerScript`, and `QtQml.WorkerScript`'s.
#[cfg(feature = "worker")]
pub static WORKER_SCRIPT: Part =
    Part::new("platform::WORKER_SCRIPT", super::worker_script::register);
/// `Ljos.Core`'s `Worker`, which runs on `WorkerScript`'s machinery.
#[cfg(feature = "worker")]
pub static WORKER: Part = Part::new("platform::WORKER", super::worker::register);
// Without the `worker` feature the parts keep their names, which a shaken
// build's list of parts may name, and register why the types are missing.
/// `QtQml`'s `WorkerScript`, left out of this build: what makes one is
/// told how to build it in.
#[cfg(not(feature = "worker"))]
pub static WORKER_SCRIPT: Part = Part::new(
    "platform::WORKER_SCRIPT",
    super::workers_left_out::register_worker_script,
);
/// `Ljos.Core`'s `Worker`, left out of this build: what makes one is told
/// how to build it in.
#[cfg(not(feature = "worker"))]
pub static WORKER: Part = Part::new("platform::WORKER", super::workers_left_out::register_worker);
/// What a script has whatever its file imports: `Qt.platform`,
/// `Qt.openUrlExternally`, `XMLHttpRequest` and `fetch`.
pub static GLOBALS: Part = Part::new("platform::GLOBALS", super::register_globals).always();

/// Every part, in the order [`crate::register`] registers them.
pub static ALL: &[&Part] = &[
    &DIALOGS,
    &CORE,
    &SENSORS,
    &NETWORK,
    &WORKER_SCRIPT,
    &WORKER,
    &GLOBALS,
];

#[cfg(test)]
mod tests {
    use ljos_engine::Engine;

    use super::*;

    #[test]
    fn register_registers_every_part_once_in_its_order() {
        let engine = Engine::new();
        crate::register(&engine);
        crate::register(&engine);
        let names: Vec<&str> = engine.registered_parts().iter().map(|p| p.name).collect();
        let all: Vec<&str> = ALL.iter().map(|p| p.name).collect();
        assert_eq!(names, all);
    }

    #[test]
    fn the_dialogs_part_names_the_files_it_loads() {
        let engine = Engine::new();
        crate::register(&engine);
        for key in DIALOGS.loads {
            assert!(
                engine.library_compiled(key).is_some(),
                "{key} is not in the library"
            );
        }
    }
}
