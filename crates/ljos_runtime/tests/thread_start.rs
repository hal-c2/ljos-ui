//! What starting a thread allocates is the runtime's, whatever App scope is
//! open meanwhile (`ljos_runtime::counting_alloc`'s rule), std's part of it
//! included. A program of its own: only a program's global allocator sees
//! what std allocates.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use ljos_runtime::{AllocTag, ComputePool, CountingAlloc, Lane};

/// The length of the held thread's name, and so the size of the copy std
/// makes of it on the new thread: one nothing else here allocates.
const NAME: usize = 4999;
/// That copy as the wrapped allocator is asked for it, its tag in front.
const COPY: usize = NAME + size_of::<usize>();

/// Set once the App scope is open: the copy is not made before.
static SCOPE_OPEN: AtomicBool = AtomicBool::new(false);
static COPY_MADE: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// The thread that starts the other: its own copies of the name go by.
    static STARTS: Cell<bool> = const { Cell::new(false) };
}

/// The system's allocator, except that the new thread's copy of its name
/// waits for the App scope. The system may start a thread at any time, so
/// this is the overlap a slow machine makes, made every time.
struct HeldBack;

// SAFETY: every call goes to `System` with the caller's own arguments.
unsafe impl GlobalAlloc for HeldBack {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.size() == COPY && !STARTS.get() {
            while !SCOPE_OPEN.load(Ordering::Acquire) {
                std::thread::yield_now();
            }
            COPY_MADE.store(true, Ordering::Release);
        }
        // SAFETY: the caller's contract is `alloc`'s.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller's contract is `dealloc`'s.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOC: CountingAlloc<HeldBack> = CountingAlloc::new(HeldBack);

/// The counts are the program's, so the tests take turns.
fn counted() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    ljos_runtime::set_alloc_counter(&ALLOC).ok();
    turn
}

/// How many allocations the app was charged for while `f` ran in its scope.
fn charged_to_the_app(f: impl FnOnce()) -> usize {
    let before = ALLOC.stats().app.allocations;
    ALLOC.tagged(AllocTag::App, f);
    ALLOC.stats().app.allocations - before
}

#[test]
fn what_std_allocates_before_a_threads_code_runs_is_not_the_apps() {
    let _turn = counted();
    STARTS.set(true);
    let thread = std::thread::Builder::new()
        .name("n".repeat(NAME))
        .spawn(|| {})
        .expect("a thread starts");
    let charged = charged_to_the_app(|| {
        SCOPE_OPEN.store(true, Ordering::Release);
        thread.join().expect("the thread ends");
    });
    // Elsewhere std may keep no copy, and there is nothing to charge.
    if cfg!(target_os = "linux") {
        assert!(
            COPY_MADE.load(Ordering::Acquire),
            "std made no copy of the thread's name, so this test held nothing back"
        );
    }
    assert_eq!(charged, 0, "allocations of the new thread's start");
}

#[test]
fn starting_a_pool_thread_in_the_apps_work_is_the_runtimes() {
    let _turn = counted();
    let pool = ComputePool::new(1, 4);
    // A job that holds nothing, so all there is to charge is the pool's.
    let charged = charged_to_the_app(|| {
        pool.spawn(Lane::Visible, || {}).expect("the pool has room");
    });
    pool.wait_idle();
    assert_eq!(charged, 0, "allocations of the queue and the thread");
}
