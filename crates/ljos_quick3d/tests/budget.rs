// An integration test of its own: its #[global_allocator] would be every other test's allocator.
//! What a node costs its parent, counted in bytes asked of the allocator,
//! per thread: a list copied to add one entry shows as bytes that grow
//! with the list's length.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use ljos::prelude::*;

struct Counting;

thread_local! {
    // A const initialiser and no destructor: the allocator may run while
    // the thread's locals are being torn down.
    static ASKED: Cell<i64> = const { Cell::new(0) };
}

fn ask(bytes: i64) {
    let _ = ASKED.try_with(|c| c.set(c.get() + bytes.max(0)));
}

// SAFETY: every call forwards to `System` unchanged; the count is a side
// effect that neither allocates nor touches the memory.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ask(l.size() as i64);
        // SAFETY: the caller's contract, passed on.
        unsafe { System.alloc(l) }
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        ask(l.size() as i64);
        // SAFETY: the caller's contract, passed on.
        unsafe { System.alloc_zeroed(l) }
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        ask(size as i64 - l.size() as i64);
        // SAFETY: the caller's contract, passed on.
        unsafe { System.realloc(p, l, size) }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: the caller's contract, passed on.
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// The bytes asked for to have a Repeater3D make `n` nodes, one row at a
/// time put `back` rows before the end, and to take them out, by the node.
fn asked_per_node(n: i32, back: i32) -> (i64, i64) {
    let e = ljos::engine();
    ljos_quick3d::register(&e);
    let mut project = ljos_compiler::Project::new(ljos::dev::EngineOracle::from_engine(&e));
    project.add(
        "Main",
        format!(
            "import QtQuick\nimport QtQuick3D
Node {{
  function grow(n) {{ for (var i = 0; i < n; i++) m.insert(Math.max(0, m.count - {back}), {{ n: i }}) }}
  function shrink() {{ while (m.count > 0) m.remove(Math.max(0, m.count - 1 - {back})) }}
  ListModel {{ id: m }}
  Repeater3D {{ model: m; Node {{}} }}
}}
"
        ),
    );
    let compiled = ljos_compiler::compile_file(&project, "Main").expect("compiles");
    let mut source = ljos::MapSource::new();
    source.insert("Main", compiled.file);
    e.set_component_source(source);
    let root = e
        .create_from_url("Main", None, Vec::new())
        .expect("created");
    let asked = |name: &str, args: &[Value]| {
        let a = ASKED.with(Cell::get);
        e.invoke_by_name(root, name, args).expect("runs");
        (ASKED.with(Cell::get) - a) / i64::from(n)
    };
    // Warm: the first node links what every later one shares.
    asked("grow", &[Value::Int(3)]);
    asked("shrink", &[]);
    let objects = e.object_count();
    let grow = asked("grow", &[Value::Int(n)]);
    assert!(e.object_count() >= objects + n as usize);
    (grow, asked("shrink", &[]))
}

/// A node costs what it costs however many the Repeater3D has made: its
/// `data` is not copied to add one or to take one out (2,000 entries are
/// 32,000 bytes).
#[test]
fn a_node_costs_the_same_however_many_its_parent_has() {
    let mut wrong = Vec::new();
    for back in [0, 1] {
        let (few, many) = (asked_per_node(200, back), asked_per_node(2000, back));
        for (what, few, many) in [("added", few.0, many.0), ("taken out", few.1, many.1)] {
            let said =
                format!("{back} from the end, {what}: {few} bytes a node of 200, {many} of 2000");
            eprintln!("{said}");
            if many - few > 2_000 {
                wrong.push(said);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
