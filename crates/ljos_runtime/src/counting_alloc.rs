//! Counting what a program allocates, and whose it is.
//!
//! The small-device budget (docs/research/16-small-devices.md) is the
//! runtime's own memory, with what the app takes counted beside it rather
//! than inside it. [`CountingAlloc`] wraps any [`GlobalAlloc`] (a device's
//! heap, or the system allocator on a host) and keeps, for each [`AllocTag`]
//! and in total, the bytes live now and the most that were live at once.
//!
//! A program installs it as its global allocator and says whose code runs:
//!
//! ```ignore
//! #[global_allocator]
//! static ALLOC: CountingAlloc<MyHeap> = CountingAlloc::new(MyHeap::new());
//!
//! let model = ALLOC.tagged(AllocTag::App, || build_the_apps_model());
//! let stats = ALLOC.stats();
//! ```
//!
//! An allocation is charged to the tag current when it is made, and freed
//! from that same tag whatever is current when it is freed, so a value the
//! app made and the runtime drops later still leaves the app's count. To
//! know it, each allocation carries its tag in a header in front of it: one
//! word, or the allocation's alignment when that is larger. The counts are
//! of the sizes asked for, without the headers, so they are what the program
//! takes and not what measuring it adds; the wrapped heap's own figures
//! include them.
//!
//! Whose an allocation is follows one rule: the app is charged for its
//! objects and what they hold, the runtime for the program it loaded and the
//! machinery that runs it. A host opens an App scope around the app's work
//! (making its objects, handing it input, running its timers), and in that
//! work the runtime still does its own: it loads files, links compiled code,
//! schedules timers and runs its subscribers (a painter's effect, say). That
//! work marks itself ([`RuntimeWork`]), and what it allocates is charged to
//! the runtime whatever scope the host opened, once the program has given its
//! allocator to [`set_alloc_counter`]. Without that, a budget that holds the
//! runtime would leave out whatever of it ran inside the app's scope. The
//! runtime's work nests, and an App scope opened inside it changes nothing.
//!
//! The current tag is one for the whole program: a device with no operating
//! system runs its loop on one thread, and a host that measures runs the
//! program the same way. Code on another thread at the same time is charged
//! to whatever that one thread said last, except on a thread the runtime
//! started for its own work (compiling scripts ahead, writing the log,
//! watching turns): that thread says so once ([`runtime_thread`]), and all it
//! allocates is the runtime's, whatever scope is open while it runs. It runs
//! whenever the system lets it, so were it charged to the open scope, an App
//! scope that happened to overlap it would be charged for its work.

use core::alloc::{GlobalAlloc, Layout};
use core::mem::{align_of, size_of};
use core::ptr;
use core::sync::atomic::{AtomicUsize, Ordering};

use crate::sync::OnceLock;

/// Whose an allocation is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum AllocTag {
    /// The runtime's own memory: the engine's tables, the reactive graph's
    /// bookkeeping, the scheduler, the host's buffers. What the budget holds.
    Runtime = 0,
    /// What the app's own objects, strings, models and pictures take,
    /// reported beside the runtime's.
    App = 1,
}

impl AllocTag {
    // A tag read back from a header or from `current`; anything else is the
    // runtime's, as nothing else is ever written.
    fn from_word(word: usize) -> Self {
        if word == AllocTag::App as usize {
            AllocTag::App
        } else {
            AllocTag::Runtime
        }
    }
}

/// The bytes one side has live and the most it had at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AllocUse {
    /// Bytes allocated and not yet freed.
    pub live: usize,
    /// The most bytes that were live at once since the start, or since the
    /// last [`CountingAlloc::reset_high_water`].
    pub high_water: usize,
    /// Allocations made since the start, freed or not: a reallocation
    /// counts as none.
    pub allocations: usize,
    /// Allocations made and not yet freed: what the heap holds blocks of
    /// now. A reallocation keeps its one.
    pub live_allocations: usize,
}

/// What [`CountingAlloc::stats`] reads: each side, and both together. The
/// total's high-water mark is the most both had live at once, which can be
/// less than the sum of the two sides' marks, as they need not peak together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AllocStats {
    /// Allocations made while [`AllocTag::Runtime`] was current.
    pub runtime: AllocUse,
    /// Allocations made while [`AllocTag::App`] was current.
    pub app: AllocUse,
    /// Both together.
    pub total: AllocUse,
}

#[derive(Debug)]
struct Counter {
    live: AtomicUsize,
    high_water: AtomicUsize,
    allocations: AtomicUsize,
    live_allocations: AtomicUsize,
}

impl Counter {
    const fn new() -> Self {
        Self {
            live: AtomicUsize::new(0),
            high_water: AtomicUsize::new(0),
            allocations: AtomicUsize::new(0),
            live_allocations: AtomicUsize::new(0),
        }
    }

    fn grow(&self, bytes: usize) {
        let live = self.live.fetch_add(bytes, Ordering::Relaxed) + bytes;
        self.high_water.fetch_max(live, Ordering::Relaxed);
    }

    fn shrink(&self, bytes: usize) {
        self.live.fetch_sub(bytes, Ordering::Relaxed);
    }

    fn read(&self) -> AllocUse {
        AllocUse {
            live: self.live.load(Ordering::Relaxed),
            high_water: self.high_water.load(Ordering::Relaxed),
            allocations: self.allocations.load(Ordering::Relaxed),
            live_allocations: self.live_allocations.load(Ordering::Relaxed),
        }
    }
}

/// A [`GlobalAlloc`] that counts what goes through it, by [`AllocTag`].
#[derive(Debug)]
pub struct CountingAlloc<A> {
    inner: A,
    current: AtomicUsize,
    // How deep the runtime's own work is ([`RuntimeWork`]): while above
    // nought, `current` is set aside. A depth rather than a saved tag, so
    // pieces of that work may end in any order.
    runtime_work: AtomicUsize,
    // Runtime, app, total.
    counters: [Counter; 3],
}

const TOTAL: usize = 2;

impl<A> CountingAlloc<A> {
    /// Counts what `inner` allocates, charging the runtime until told
    /// otherwise: what a program does before it starts its app is the
    /// runtime's.
    pub const fn new(inner: A) -> Self {
        Self {
            inner,
            current: AtomicUsize::new(AllocTag::Runtime as usize),
            runtime_work: AtomicUsize::new(0),
            counters: [Counter::new(), Counter::new(), Counter::new()],
        }
    }

    /// The wrapped allocator, for its own figures (a heap's free bytes, say).
    pub fn inner(&self) -> &A {
        &self.inner
    }

    /// The tag the host's scope charges: what new allocations are charged
    /// to outside the runtime's own work.
    pub fn current(&self) -> AllocTag {
        AllocTag::from_word(self.current.load(Ordering::Relaxed))
    }

    /// The tag a new allocation is charged to now: the runtime's while its
    /// own work runs, the host's scope otherwise.
    pub fn charging(&self) -> AllocTag {
        if self.runtime_work.load(Ordering::Relaxed) > 0 || on_runtime_thread() {
            AllocTag::Runtime
        } else {
            self.current()
        }
    }

    /// Charges new allocations to `tag` until the guard is dropped, then to
    /// the tag that was current before, so scopes nest.
    pub fn enter(&self, tag: AllocTag) -> TagGuard<'_, A> {
        let before = AllocTag::from_word(self.current.swap(tag as usize, Ordering::Relaxed));
        TagGuard {
            alloc: self,
            before,
        }
    }

    /// Runs `f` with its allocations charged to `tag`.
    pub fn tagged<R>(&self, tag: AllocTag, f: impl FnOnce() -> R) -> R {
        let _guard = self.enter(tag);
        f()
    }

    /// Each side's counts, and both together.
    pub fn stats(&self) -> AllocStats {
        AllocStats {
            runtime: self.counters[AllocTag::Runtime as usize].read(),
            app: self.counters[AllocTag::App as usize].read(),
            total: self.counters[TOTAL].read(),
        }
    }

    /// Starts every high-water mark again from what is live now, so a phase
    /// (a minute of running after start-up, say) is measured on its own.
    pub fn reset_high_water(&self) {
        for counter in &self.counters {
            counter
                .high_water
                .store(counter.live.load(Ordering::Relaxed), Ordering::Relaxed);
        }
    }

    fn charge(&self, tag: AllocTag, bytes: usize) {
        self.counters[tag as usize].grow(bytes);
        self.counters[TOTAL].grow(bytes);
    }

    fn release(&self, tag: AllocTag, bytes: usize) {
        self.counters[tag as usize].shrink(bytes);
        self.counters[TOTAL].shrink(bytes);
    }

    fn counted(&self, tag: AllocTag) {
        for counter in [&self.counters[tag as usize], &self.counters[TOTAL]] {
            counter.allocations.fetch_add(1, Ordering::Relaxed);
            counter.live_allocations.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn freed(&self, tag: AllocTag) {
        for counter in [&self.counters[tag as usize], &self.counters[TOTAL]] {
            counter.live_allocations.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

/// Restores the tag that was current before [`CountingAlloc::enter`].
#[derive(Debug)]
#[must_use = "the tag is current only while the guard lives"]
pub struct TagGuard<'a, A> {
    alloc: &'a CountingAlloc<A>,
    before: AllocTag,
}

impl<A> Drop for TagGuard<'_, A> {
    fn drop(&mut self) {
        self.alloc
            .current
            .store(self.before as usize, Ordering::Relaxed);
    }
}

/// What the runtime tells the program's allocator about its own work
/// ([`set_alloc_counter`]). [`CountingAlloc`] is one.
pub trait RuntimeWorkCounter: Sync {
    /// The runtime's own work starts: what is allocated until it ends is
    /// the runtime's, whatever scope is current.
    fn runtime_work_begins(&self);
    /// That work ends. Each end matches one start, in any order.
    fn runtime_work_ends(&self);
}

impl<A: Sync> RuntimeWorkCounter for CountingAlloc<A> {
    fn runtime_work_begins(&self) {
        self.runtime_work.fetch_add(1, Ordering::Relaxed);
    }

    fn runtime_work_ends(&self) {
        self.runtime_work.fetch_sub(1, Ordering::Relaxed);
    }
}

static COUNTER: OnceLock<&'static dyn RuntimeWorkCounter> = OnceLock::new();

/// Gives the runtime the program's counting allocator, so the runtime's own
/// work is charged to it wherever it runs (the module's rule). A program
/// that counts calls it once, before its app starts:
///
/// ```ignore
/// ljos_runtime::set_alloc_counter(&ALLOC).ok();
/// ```
///
/// # Errors
///
/// Hands `counter` back when one was given already.
pub fn set_alloc_counter(
    counter: &'static dyn RuntimeWorkCounter,
) -> Result<(), &'static dyn RuntimeWorkCounter> {
    COUNTER.set(counter).map_err(|_| counter)
}

/// The runtime's own work, while it lives: what is allocated meanwhile is
/// charged to the runtime ([`set_alloc_counter`]). Free of cost but one
/// load when no program counts.
#[must_use = "the work is the runtime's only while this lives"]
pub struct RuntimeWork {
    counter: Option<&'static dyn RuntimeWorkCounter>,
}

impl core::fmt::Debug for RuntimeWork {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("RuntimeWork")
            .field("counted", &self.counter.is_some())
            .finish()
    }
}

impl RuntimeWork {
    pub fn begin() -> Self {
        let counter = COUNTER.get().copied();
        if let Some(c) = counter {
            c.runtime_work_begins();
        }
        Self { counter }
    }
}

impl Drop for RuntimeWork {
    fn drop(&mut self) {
        if let Some(c) = self.counter {
            c.runtime_work_ends();
        }
    }
}

/// Runs `f` as the runtime's own work ([`RuntimeWork`]).
pub fn runtime_work<R>(f: impl FnOnce() -> R) -> R {
    let _work = RuntimeWork::begin();
    f()
}

#[cfg(feature = "std")]
std::thread_local! {
    // A constant start and no destructor, so reading it from the allocator
    // allocates nothing, on any thread and while one ends.
    static RUNTIME_THREAD: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
}

/// Says the calling thread is one the runtime started for its own work:
/// from now until it ends, all it allocates is the runtime's, whatever scope
/// another thread has open (the module's rule). A thread does not pass it on
/// to the threads it starts. Nothing without `std`, which has one thread.
pub fn runtime_thread() {
    #[cfg(feature = "std")]
    {
        // Only fails while the thread ends, when there is nothing left to say.
        let _ = RUNTIME_THREAD.try_with(|t| t.set(true));
    }
}

fn on_runtime_thread() -> bool {
    #[cfg(feature = "std")]
    {
        RUNTIME_THREAD
            .try_with(core::cell::Cell::get)
            .unwrap_or(false)
    }
    #[cfg(not(feature = "std"))]
    {
        false
    }
}

// The header in front of an allocation: one word for its tag, or the
// allocation's alignment when larger, so what follows stays aligned. The tag
// is in the header's last word, right before the pointer handed out.
fn header(layout: Layout) -> usize {
    layout.align().max(size_of::<usize>())
}

// The layout asked of the wrapped allocator: the header, then the
// allocation, aligned to at least a word so the tag can be written in place.
fn with_header(layout: Layout) -> Option<Layout> {
    let size = layout.size().checked_add(header(layout))?;
    Layout::from_size_align(size, layout.align().max(align_of::<usize>())).ok()
}

impl<A: GlobalAlloc> CountingAlloc<A> {
    // SAFETY (for callers): as `GlobalAlloc::alloc`, `layout` has a non-zero
    // size.
    unsafe fn alloc_with(&self, layout: Layout, zeroed: bool) -> *mut u8 {
        let Some(outer) = with_header(layout) else {
            return ptr::null_mut();
        };
        // SAFETY: `outer` is at least as large as `layout`, so non-zero.
        let base = unsafe {
            if zeroed {
                self.inner.alloc_zeroed(outer)
            } else {
                self.inner.alloc(outer)
            }
        };
        if base.is_null() {
            return base;
        }
        let tag = self.charging();
        // SAFETY: `base` holds `header + size` bytes, so `base + header` is
        // in it, and the word before it is the header's last, aligned
        // because the header is a multiple of a word and `base` is
        // word-aligned.
        let user = unsafe {
            let user = base.add(header(layout));
            user.cast::<usize>().sub(1).write(tag as usize);
            user
        };
        self.charge(tag, layout.size());
        self.counted(tag);
        user
    }
}

// SAFETY: every pointer handed out is `header` bytes into a block the
// wrapped allocator gave for `with_header(layout)`, which `dealloc` and
// `realloc` hand back with that same layout; alignment is at least the one
// asked for, as the header is a multiple of it.
unsafe impl<A: GlobalAlloc> GlobalAlloc for CountingAlloc<A> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's contract is `alloc`'s.
        unsafe { self.alloc_with(layout, false) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's contract is `alloc_zeroed`'s.
        unsafe { self.alloc_with(layout, true) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from `alloc` with this `layout`, so the header
        // is in front of it and `with_header` gave a layout then.
        unsafe {
            let tag = AllocTag::from_word(ptr.cast::<usize>().sub(1).read());
            let outer = with_header(layout).unwrap_unchecked();
            self.inner.dealloc(ptr.sub(header(layout)), outer);
            self.release(tag, layout.size());
            self.freed(tag);
        }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // The block keeps the tag it was made with: the header is copied
        // with it, and whoever grows it is not charged for what was already
        // there.
        let head = header(layout);
        let Some(new_outer) = new_size.checked_add(head) else {
            return ptr::null_mut();
        };
        if Layout::from_size_align(new_outer, layout.align().max(align_of::<usize>())).is_err() {
            return ptr::null_mut();
        }
        // SAFETY: `ptr` came from `alloc` with this `layout`; the new size
        // was checked to make a valid layout with the same alignment.
        unsafe {
            let tag = AllocTag::from_word(ptr.cast::<usize>().sub(1).read());
            let outer = with_header(layout).unwrap_unchecked();
            let base = self.inner.realloc(ptr.sub(head), outer, new_outer);
            if base.is_null() {
                return base;
            }
            if new_size >= layout.size() {
                self.charge(tag, new_size - layout.size());
            } else {
                self.release(tag, layout.size() - new_size);
            }
            base.add(head)
        }
    }
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use std::alloc::System;

    // A wrapper of its own rather than the test binary's global allocator,
    // so other tests running at the same time are not counted.
    fn counting() -> CountingAlloc<System> {
        CountingAlloc::new(System)
    }

    fn alloc(a: &CountingAlloc<System>, size: usize, align: usize) -> (*mut u8, Layout) {
        let layout = Layout::from_size_align(size, align).unwrap();
        // SAFETY: a non-zero size.
        let ptr = unsafe { a.alloc(layout) };
        assert!(!ptr.is_null());
        assert_eq!(ptr as usize % align, 0, "aligned to {align}");
        (ptr, layout)
    }

    #[test]
    fn each_side_and_the_total_keep_live_and_high_water() {
        let a = counting();
        let (r, rl) = alloc(&a, 100, 1);
        let (p, pl) = a.tagged(AllocTag::App, || alloc(&a, 40, 8));
        let s = a.stats();
        assert_eq!(
            s.runtime,
            AllocUse {
                live: 100,
                high_water: 100,
                allocations: 1,
                live_allocations: 1,
            }
        );
        assert_eq!(
            s.app,
            AllocUse {
                live: 40,
                high_water: 40,
                allocations: 1,
                live_allocations: 1,
            }
        );
        assert_eq!(
            s.total,
            AllocUse {
                live: 140,
                high_water: 140,
                allocations: 2,
                live_allocations: 2,
            }
        );
        // SAFETY: from `alloc` with these layouts.
        unsafe {
            a.dealloc(r, rl);
            a.dealloc(p, pl);
        }
        let s = a.stats();
        assert_eq!((s.runtime.live, s.runtime.high_water), (0, 100));
        assert_eq!((s.app.live, s.app.high_water), (0, 40));
        assert_eq!((s.total.live, s.total.high_water), (0, 140));
        // What was made is still counted; what is live is not.
        assert_eq!((s.total.allocations, s.total.live_allocations), (2, 0));
        assert_eq!((s.app.allocations, s.app.live_allocations), (1, 0));
    }

    #[test]
    fn a_block_is_freed_from_the_side_that_made_it() {
        let a = counting();
        let (p, pl) = a.tagged(AllocTag::App, || alloc(&a, 64, 16));
        assert_eq!(a.current(), AllocTag::Runtime);
        // SAFETY: from `alloc` with this layout.
        unsafe { a.dealloc(p, pl) };
        let s = a.stats();
        assert_eq!(s.app.live, 0);
        assert_eq!(s.runtime.live, 0);
    }

    #[test]
    fn a_reallocation_keeps_its_tag_and_its_contents() {
        let a = counting();
        let (p, pl) = a.tagged(AllocTag::App, || alloc(&a, 8, 4));
        // SAFETY: `p` holds 8 bytes.
        unsafe { p.copy_from(b"ljos-rt!".as_ptr(), 8) };
        // SAFETY: from `alloc` with this layout; the runtime is current now.
        let q = unsafe { a.realloc(p, pl, 4096) };
        assert!(!q.is_null());
        // SAFETY: `q` holds at least the 8 bytes copied over.
        assert_eq!(unsafe { core::slice::from_raw_parts(q, 8) }, b"ljos-rt!");
        let s = a.stats();
        assert_eq!((s.app.live, s.app.allocations), (4096, 1));
        assert_eq!(s.app.live_allocations, 1);
        assert_eq!(s.runtime.live, 0);
        let ql = Layout::from_size_align(4096, 4).unwrap();
        // SAFETY: the reallocated block, with its new size.
        let r = unsafe { a.realloc(q, ql, 16) };
        assert_eq!(a.stats().app.live, 16);
        // SAFETY: the block as it is now.
        unsafe { a.dealloc(r, Layout::from_size_align(16, 4).unwrap()) };
        let s = a.stats();
        assert_eq!((s.app.live, s.app.high_water), (0, 4096));
        assert_eq!((s.app.allocations, s.app.live_allocations), (1, 0));
    }

    #[test]
    fn the_runtimes_own_work_is_the_runtimes_inside_an_app_scope() {
        let a = counting();
        let app = a.enter(AllocTag::App);
        a.runtime_work_begins();
        let (p, pl) = alloc(&a, 48, 8);
        // A scope the host opens inside it changes nothing.
        let (q, ql) = a.tagged(AllocTag::App, || alloc(&a, 16, 8));
        a.runtime_work_begins();
        a.runtime_work_ends();
        assert_eq!(a.charging(), AllocTag::Runtime, "work nests");
        a.runtime_work_ends();
        let (r, rl) = alloc(&a, 8, 8);
        drop(app);
        let s = a.stats();
        assert_eq!((s.runtime.live, s.app.live), (64, 8));
        // SAFETY: from `alloc` with these layouts.
        unsafe {
            a.dealloc(p, pl);
            a.dealloc(q, ql);
            a.dealloc(r, rl);
        }
        assert_eq!(a.stats().total.live, 0);
    }

    #[test]
    fn a_runtime_thread_is_the_runtimes_whatever_scope_is_open() {
        let a = counting();
        let app = a.enter(AllocTag::App);
        let (mine, theirs) = std::thread::scope(|s| {
            let runtimes = s.spawn(|| {
                runtime_thread();
                let (p, pl) = alloc(&a, 4096, 8);
                // SAFETY: from `alloc` with this layout.
                unsafe { a.dealloc(p, pl) };
                a.charging()
            });
            // A thread that has not said so is charged to the open scope.
            let other = s.spawn(|| a.charging()).join().unwrap();
            (runtimes.join().unwrap(), other)
        });
        assert_eq!((mine, theirs), (AllocTag::Runtime, AllocTag::App));
        assert_eq!(a.charging(), AllocTag::App, "the scope's own thread");
        drop(app);
        let s = a.stats();
        assert_eq!((s.runtime.high_water, s.app.high_water), (4096, 0));
    }

    #[test]
    fn scopes_nest_and_a_phase_can_be_measured_on_its_own() {
        let a = counting();
        let outer = a.enter(AllocTag::App);
        a.tagged(AllocTag::Runtime, || {
            assert_eq!(a.current(), AllocTag::Runtime)
        });
        assert_eq!(a.current(), AllocTag::App);
        drop(outer);
        assert_eq!(a.current(), AllocTag::Runtime);

        let (p, pl) = alloc(&a, 1000, 1);
        // SAFETY: from `alloc` with this layout.
        unsafe { a.dealloc(p, pl) };
        let (q, ql) = alloc(&a, 10, 1);
        a.reset_high_water();
        assert_eq!(a.stats().runtime.high_water, 10);
        // SAFETY: from `alloc` with this layout.
        unsafe { a.dealloc(q, ql) };
    }

    #[test]
    fn large_alignments_and_zeroed_blocks() {
        let a = counting();
        let layout = Layout::from_size_align(24, 256).unwrap();
        // SAFETY: a non-zero size.
        let p = unsafe { a.alloc_zeroed(layout) };
        assert_eq!(p as usize % 256, 0);
        // SAFETY: 24 bytes were allocated.
        assert!(
            unsafe { core::slice::from_raw_parts(p, 24) }
                .iter()
                .all(|b| *b == 0)
        );
        assert_eq!(a.stats().runtime.live, 24);
        // SAFETY: from `alloc_zeroed` with this layout.
        unsafe { a.dealloc(p, layout) };
        assert_eq!(a.stats().total.live, 0);
    }
}
