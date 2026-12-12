//! What an application waits on as it starts, off its Engine thread: a
//! question to the desktop asked once, as for its settings, whose answer
//! may change what it shows. The UI thread sleeps meanwhile, yet the
//! application has not settled: the answer will wake it. An inspector
//! asked whether it is asleep says so (`app_watch`'s `until_asleep`).
//!
//! Each wait is held while it lasts and let go when dropped; whoever
//! listens is told of each change, so nothing polls.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Instant;

type Heard = Arc<dyn Fn() + Send + Sync>;

/// The waits of a process, or of a test's own.
#[derive(Default)]
pub struct StartupWaits {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    next: u64,
    /// Each wait by id, with what it waits on and since when.
    waits: Vec<(u64, String, Instant)>,
    heard: Vec<Heard>,
}

impl std::fmt::Debug for StartupWaits {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StartupWaits")
            .field("waiting", &self.waiting())
            .finish_non_exhaustive()
    }
}

/// One wait, held until it is dropped.
#[derive(Debug)]
pub struct StartupWait {
    waits: Arc<StartupWaits>,
    id: u64,
}

impl StartupWaits {
    /// Waits of their own, for a test.
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    /// The process's.
    pub fn global() -> Arc<Self> {
        static GLOBAL: OnceLock<Arc<StartupWaits>> = OnceLock::new();
        Arc::clone(GLOBAL.get_or_init(StartupWaits::new))
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Waits on `what` (`org.freedesktop.portal.Settings.ReadAll`, say)
    /// until what is returned is dropped.
    pub fn begin(self: &Arc<Self>, what: impl Into<String>) -> StartupWait {
        let id = {
            let mut inner = self.inner();
            inner.next += 1;
            let id = inner.next;
            inner.waits.push((id, what.into(), Instant::now()));
            id
        };
        self.changed();
        StartupWait {
            waits: Arc::clone(self),
            id,
        }
    }

    /// What is waited on, and since when, the longest first. A wait that
    /// moved on waits since its step began, so the order is by that and
    /// not by when each wait began.
    pub fn waiting(&self) -> Vec<(String, Instant)> {
        let mut waiting: Vec<(String, Instant)> = self
            .inner()
            .waits
            .iter()
            .map(|(_, what, since)| (what.clone(), *since))
            .collect();
        waiting.sort_by_key(|(_, since)| *since);
        waiting
    }

    /// Calls `heard` whenever a wait begins, moves on or ends, on the
    /// thread where it did.
    pub fn on_change(&self, heard: impl Fn() + Send + Sync + 'static) {
        self.inner().heard.push(Arc::new(heard));
    }

    /// Told outside the lock, so that a listener may ask what is waited on.
    fn changed(&self) {
        let heard: Vec<Heard> = self.inner().heard.clone();
        for h in heard {
            h();
        }
    }
}

impl StartupWait {
    /// The same wait goes on to `what`, the next step of it, from now.
    pub fn now(&self, what: impl Into<String>) {
        {
            let mut inner = self.waits.inner();
            if let Some(w) = inner.waits.iter_mut().find(|w| w.0 == self.id) {
                w.1 = what.into();
                w.2 = Instant::now();
            }
        }
        self.waits.changed();
    }
}

impl Drop for StartupWait {
    fn drop(&mut self) {
        self.waits.inner().waits.retain(|w| w.0 != self.id);
        self.waits.changed();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[test]
    fn a_wait_lasts_while_it_is_held_and_each_change_is_told() {
        let waits = StartupWaits::new();
        let told = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&told);
        waits.on_change(move || {
            counted.fetch_add(1, Ordering::SeqCst);
        });
        let wait = waits.begin("org.freedesktop.DBus.Hello");
        assert_eq!(waits.waiting()[0].0, "org.freedesktop.DBus.Hello");
        wait.now("org.freedesktop.portal.Settings.ReadAll");
        assert_eq!(
            waits.waiting()[0].0,
            "org.freedesktop.portal.Settings.ReadAll"
        );
        drop(wait);
        assert!(waits.waiting().is_empty());
        assert_eq!(told.load(Ordering::SeqCst), 3);
    }

    /// A wait that moved on to its next step waits since then, so one
    /// begun after it and still on its first step is the longer.
    #[test]
    fn the_longest_wait_is_first_after_an_earlier_one_moved_on() {
        let waits = StartupWaits::new();
        let first = waits.begin("org.freedesktop.DBus.Hello");
        let _second = waits.begin("org.a11y.Bus.GetAddress");
        first.now("org.freedesktop.portal.Settings.ReadAll");
        let waiting: Vec<String> = waits.waiting().into_iter().map(|(what, _)| what).collect();
        assert_eq!(
            waiting,
            [
                "org.a11y.Bus.GetAddress",
                "org.freedesktop.portal.Settings.ReadAll"
            ]
        );
    }
}
