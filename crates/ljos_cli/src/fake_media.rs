//! `--fake-media-devices`: fake cameras and microphones in place of the
//! system's, for tests and CI on a machine with neither. `ljos run`,
//! `render`, `test` and `audit` take it; a shipped application has no
//! such switch, since it is the CLI's and not the runtime's.

use clap::Args;
use ljos_engine::Engine;

#[derive(Args, Clone, Copy, Debug, Default)]
pub(crate) struct FakeMedia {
    /// Puts fake media devices where the system's are, as Chromium's
    /// `--use-fake-device-for-media-stream` does: the camera
    /// `fake_device_0`, whose 640x480 picture moves at 20 a second, and
    /// the microphones `Fake Default Audio Input`, `Fake Audio Input 1`
    /// and `Fake Audio Input 2`, which hear 440, 660 and 880 Hz tones at
    /// half of full scale. For tests and CI: a call can then be made end
    /// to end on a machine with no camera and no microphone.
    /// `LJOS_FAKE_MEDIA_DEVICES` set to anything but nothing, `0`,
    /// `false`, `no` or `off` says the same.
    #[arg(long)]
    fake_media_devices: bool,
}

/// Whether the environment asks for the fakes. Read here rather than by
/// clap: clap refuses a flag's variable that is set but empty, which a CI
/// job's `LJOS_FAKE_MEDIA_DEVICES: ${{ … }}` easily is.
fn asked_by_environment() -> bool {
    std::env::var_os("LJOS_FAKE_MEDIA_DEVICES").is_some_and(|v| {
        let v = v.to_string_lossy().trim().to_ascii_lowercase();
        !matches!(v.as_str(), "" | "0" | "false" | "no" | "off")
    })
}

impl FakeMedia {
    /// Whether the command line names the option. A run that has no devices
    /// refuses that; the variable is set for a whole job, and says nothing
    /// of one run.
    pub(crate) fn is_named(self) -> bool {
        self.fake_media_devices
    }

    /// Puts the fakes in on `engine` when asked to; after the modules are
    /// registered and before anything captures.
    pub(crate) fn install(self, engine: &Engine) {
        if self.fake_media_devices || asked_by_environment() {
            // The handles share the fakes with the Engine: nothing here
            // needs to add or take one away while the program runs.
            let _ = ljos_media::use_fake_devices(engine);
        }
    }
}
