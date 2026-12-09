//! The native side of the scenarios' own receiver
//! (`android/src/dev/ljos/scenarios/ScenarioReceiver.java`), which the
//! system may run in a process it started for the broadcast alone, with
//! no activity and so no application thread.

use jni::EnvUnowned;
use jni::objects::{JClass, JString};

/// What the receiver heard, among the scenario's files, which the runner
/// removes before each scenario: one left by an earlier run would pass
/// the next whatever the receiver did.
const HEARD: &str = "qml/receiver-heard.txt";

/// Writes `what` to [`HEARD`] below `files_dir`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ljos_scenarios_ScenarioReceiver_nativeHeard<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    files_dir: JString<'caller>,
    what: JString<'caller>,
) {
    unowned
        .with_env(|env| -> jni::errors::Result<()> {
            let dir = files_dir.try_to_string(env)?;
            let what = what.try_to_string(env)?;
            // Unwritten, the scenario finds no file that holds it, and says so.
            let _ = std::fs::write(std::path::Path::new(&dir).join(HEARD), what);
            Ok(())
        })
        .resolve::<jni::errors::ThrowRuntimeExAndDefault>();
}
