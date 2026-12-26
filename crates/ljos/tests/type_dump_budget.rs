// Kept out of tests/it: its #[global_allocator] would be every module's allocator.
//! What a type dump of every module the toolkit registers keeps on the
//! heap, counted exactly. `ljos run` and `ljos observe` build their type
//! oracle from a dump of the live engine; once that kept every file of
//! every style it read to describe a type, and `ljos observe` held 38 MB
//! more than it had (#1456). A change that makes the dump keep more fails
//! here first: raise the pin only for what the dump has to keep.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

thread_local! {
    // A const initialiser and no destructor: the allocator may run while
    // the thread's locals are being torn down.
    static LIVE: Cell<i64> = const { Cell::new(0) };
}

fn keep(bytes: i64) {
    let _ = LIVE.try_with(|c| c.set(c.get() + bytes));
}

fn live() -> i64 {
    LIVE.with(Cell::get)
}

// SAFETY: every call forwards to `System` unchanged; the count is a side
// effect that neither allocates nor touches the memory.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        keep(l.size() as i64);
        // SAFETY: the caller's contract, passed on.
        unsafe { System.alloc(l) }
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        keep(l.size() as i64);
        // SAFETY: the caller's contract, passed on.
        unsafe { System.alloc_zeroed(l) }
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        keep(size as i64 - l.size() as i64);
        // SAFETY: the caller's contract, passed on.
        unsafe { System.realloc(p, l, size) }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        keep(-(l.size() as i64));
        // SAFETY: the caller's contract, passed on.
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// The bytes a dump of [`ljos::engine`]'s modules may leave on the heap:
/// the types it describes and the dump itself, and none of the files it
/// read for them. 2,819,448 with no native style when pinned on
/// 2026-12-16; keeping the files was about 25 MB more.
const DUMP_KEEPS: i64 = 2_900_000;

/// The same with every native style compiled in, as CI's workspace build
/// unifies `ljos_styles/all`: each style describes its controls' types
/// too. 6,966,338 when pinned on 2026-12-16. A build with some of the
/// styles keeps less than one with all of them.
const DUMP_KEEPS_WITH_STYLES: i64 = 7_100_000;

#[test]
fn a_type_dump_keeps_its_types_and_not_the_files_it_read() {
    let budget = if ljos_styles::style_names().next().is_none() {
        DUMP_KEEPS
    } else {
        DUMP_KEEPS_WITH_STYLES
    };
    let engine = ljos::engine();
    let before = live();
    let dump = engine.type_dump();
    let kept = live() - before;
    // Shown by `--nocapture`: how near the budget a build is.
    println!("the dump keeps {kept} bytes of {budget}");
    assert!(!dump.modules.is_empty());
    assert!(
        kept <= budget,
        "the dump kept {kept} bytes, over its budget of {budget}"
    );
}
