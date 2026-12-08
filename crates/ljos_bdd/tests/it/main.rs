//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.

mod scroll_copies;
mod watchdog;
mod x11_icon;

/// The desktop sandbox (`LJOS_BDD_DESKTOP`) is one sway session: the tests that open
/// windows in it take turns, as they did when each was its own program, so one's window
/// never tiles beside another's picture.
fn one_desktop_at_a_time() -> std::sync::MutexGuard<'static, ()> {
    static DESKTOP: std::sync::Mutex<()> = std::sync::Mutex::new(());
    DESKTOP
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
