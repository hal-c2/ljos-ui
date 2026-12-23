//! How often a thread of this process went to sleep, read once it has: the
//! difference between two readings is the times it was woken between them.
#![cfg(all(target_os = "linux", feature = "http"))]

use std::path::Path;
use std::time::{Duration, Instant};

/// The running thread, as `/proc` lists it. A tool that answers with it
/// names the thread its server runs on, which other tests' servers in this
/// process have one of too.
pub fn this_thread() -> String {
    let thread = std::fs::read_link("/proc/thread-self").unwrap();
    Path::new("/proc").join(thread).display().to_string()
}

/// Waits until `thread` sleeps, and says how often it went to sleep so far.
/// The count comes first and last: a thread that was woken between is read
/// again.
pub fn sleeps(thread: &str) -> u64 {
    let count = || {
        let status = std::fs::read_to_string(format!("{thread}/status")).unwrap();
        status
            .lines()
            .find_map(|l| l.strip_prefix("voluntary_ctxt_switches:"))
            .unwrap()
            .trim()
            .parse::<u64>()
            .unwrap()
    };
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let before = count();
        // The kernel says `running` of a thread that does not sleep, and
        // otherwise answers once it is off its processor.
        let asleep = std::fs::read_to_string(format!("{thread}/syscall")).unwrap();
        if asleep.trim_end() != "running" && count() == before {
            return before;
        }
        assert!(Instant::now() < until, "{thread} does not rest");
        std::thread::yield_now();
    }
}
