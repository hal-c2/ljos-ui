//! The cross-check of compiled code (ARCHITECTURE.md §5.4, the amendment
//! for shipped files) against code that is wrong on purpose: it has to see
//! every way compiled code can differ from the dynamic tiers, and nothing
//! where the two agree.
//!
//! The code here is written by hand, as `ljos_aot` would generate it, and
//! registered for the content of the file the harness compiles.

use crate::support;

use std::cell::Cell;
use std::time::Duration;

use ljos_engine::aot::{
    BinaryOp, Builtin, Code, File, Frame, Kind, PropSite, Stop, UnaryOp, Value, make,
};
use ljos_engine::{Engine, LjosObject, ObjectId, QtObject, ljos_impl};
use ljos_runtime::Fault;
use support::{Harness, engine};

const MAIN: &str = r#"import QtQuick
Item {
    id: root
    property int count: 0
    property real r: 0
    property int a: 0
    property int b: 0
    property string order: ""
    property real nought: count * 0
    property real sum: a + b * 0
    property real twice: count * 2
    signal ping(int n)
    onPing: (n) => { order = order + "p" + n }
    onRChanged: ping(r)
    onCountChanged: { a = count; b = count }
    function go() { count = 5; count = 6; return "made by no createObject" }
}
"#;

/// The properties the code names, by site.
const COUNT: usize = 0;
const A: usize = 1;
const A_SET: usize = 2;
const R: usize = 3;
const COUNT_SET: usize = 4;
const B: usize = 5;

static PROPS: &[PropSite] = &[
    PropSite {
        name: "count",
        kind: Kind::Number,
        write: false,
    },
    PropSite {
        name: "a",
        kind: Kind::Number,
        write: false,
    },
    PropSite {
        name: "a",
        kind: Kind::Number,
        write: true,
    },
    PropSite {
        name: "r",
        kind: Kind::Number,
        write: false,
    },
    PropSite {
        name: "count",
        kind: Kind::Number,
        write: true,
    },
    PropSite {
        name: "b",
        kind: Kind::Number,
        write: false,
    },
];

/// The code of the expression on `line` of the file `key`, the rest
/// running dynamically, registered for the file as the harness compiles
/// it.
fn register(h: &Harness, key: &str, code: &[(u32, Code)]) -> Result<(), ljos_engine::EngineError> {
    register_sites(h, key, PROPS, code)
}

fn register_sites(
    h: &Harness,
    key: &str,
    props: &'static [PropSite],
    code: &[(u32, Code)],
) -> Result<(), ljos_engine::EngineError> {
    let file = h.engine.component_source().unwrap().load(key).unwrap();
    let mut exprs: Vec<Option<Code>> = vec![None; file.exprs.len()];
    for (line, c) in code {
        let at = file
            .exprs
            .iter()
            .position(|b| b.span.line == *line)
            .unwrap_or_else(|| panic!("no expression on line {line}"));
        exprs[at] = Some(*c);
    }
    let compiled: &'static File = Box::leak(Box::new(File {
        name: "Main.qml",
        content: ljos_ir::aot::content_key(&file),
        context: "Main",
        texts: &[],
        props,
        signals: &["ping"],
        methods: &[],
        exprs: Box::leak(exprs.into_boxed_slice()),
        scripts: &[],
    }));
    h.engine.register_compiled(Box::leak(Box::new([compiled])))
}

fn made(h: &Harness) -> ObjectId {
    h.engine
        .create_from_url("Main", None, Vec::new())
        .expect("Main.qml creates")
}

fn world(code: &[(u32, Code)]) -> (Harness, ObjectId) {
    let h = engine();
    h.engine.set_aot_check(true);
    h.files(&[("Main", MAIN)]);
    register(&h, "Main", code).unwrap();
    let root = made(&h);
    (h, root)
}

fn differ(e: &Engine, warnings: &[String]) -> usize {
    let said = warnings
        .iter()
        .filter(|w| w.contains("compiled code and the dynamic tiers differ"))
        .count();
    assert_eq!(said as u64, e.aot_stats().mismatches, "{warnings:?}");
    said
}

/// `onCountChanged`, without the write of `b`.
fn drops_a_write(f: &Frame<'_>) -> Result<Value, Stop> {
    let o = f.object(0, 0)?;
    let count = f.prop(o, COUNT)?;
    let a = f.prop(o, A_SET)?;
    let n = f.num(o, count)?;
    f.set(o, a, Value::Real(n))?;
    Ok(Value::Undefined)
}

#[test]
fn a_handler_that_leaves_out_a_write_is_a_mismatch() {
    let (h, root) = world(&[(15, drops_a_write)]);
    h.set(root, "count", Value::Int(1));
    assert_eq!(differ(&h.engine, &h.warnings()), 1);
    // The dynamic tiers made the effects.
    assert_eq!(h.num(root, "b"), 1.0);
}

/// `sum: a + b * 0`, without the read of `b`: the same value, and no
/// dependency on `b`.
fn misses_a_read(f: &Frame<'_>) -> Result<Value, Stop> {
    let o = f.object(0, 0)?;
    let a = f.prop(o, A)?;
    Ok(Value::Real(f.num(o, a)?))
}

#[test]
fn a_binding_that_does_not_read_what_it_depends_on_is_a_mismatch() {
    let (h, root) = world(&[(10, misses_a_read)]);
    // Bindings run when read.
    assert_eq!(h.num(root, "sum"), 0.0);
    let warnings = h.warnings();
    assert_eq!(differ(&h.engine, &warnings), 1);
    let text = warnings
        .iter()
        .find(|w| w.contains("differ"))
        .map(ToString::to_string)
        .unwrap_or_default();
    // The expression's text stops at its own end: the next function's label
    // named another property.
    assert!(text.contains("b * 0"), "{text}");
    assert!(!text.contains("twice"), "{text}");
}

/// `sum: a + b * 0`, as it should be.
fn reads_both(f: &Frame<'_>) -> Result<Value, Stop> {
    let o = f.object(0, 0)?;
    let (a, b) = (f.prop(o, A)?, f.prop(o, B)?);
    let a = f.num(o, a)?;
    let b = f.num(o, b)?;
    Ok(Value::Real(a + b * 0.0))
}

#[test]
fn a_binding_that_reads_what_the_script_reads_agrees() {
    let (h, root) = world(&[(10, reads_both)]);
    assert_eq!(h.num(root, "sum"), 0.0);
    h.set(root, "a", Value::Int(3));
    assert_eq!(h.num(root, "sum"), 3.0);
    assert_eq!(differ(&h.engine, &h.warnings()), 0);
    assert!(
        h.engine.aot_stats().checked >= 2,
        "{:?}",
        h.engine.aot_stats()
    );
}

/// `nought: count * 0`, giving `-0`.
fn negative_zero(f: &Frame<'_>) -> Result<Value, Stop> {
    let o = f.object(0, 0)?;
    let count = f.prop(o, COUNT)?;
    Ok(Value::Real(-(f.num(o, count)? * 0.0)))
}

#[test]
fn minus_zero_for_zero_is_a_mismatch() {
    let (h, root) = world(&[(9, negative_zero)]);
    assert_eq!(h.num(root, "nought"), 0.0);
    assert_eq!(differ(&h.engine, &h.warnings()), 1);
}

/// `onRChanged: ping(r)`, emitting the number as it is: the engine makes
/// it the `int` the signal declares.
fn emits_a_real(f: &Frame<'_>) -> Result<Value, Stop> {
    let o = f.object(0, 0)?;
    let r = f.prop(o, R)?;
    let ping = f.signal(o, 0)?;
    let n = f.num(o, r)?;
    f.emit(o, ping, &[Value::Real(n)])?;
    Ok(Value::Undefined)
}

#[test]
fn a_signal_argument_is_compared_as_the_signal_declares_it() {
    let (h, root) = world(&[(14, emits_a_real)]);
    h.set(root, "r", Value::Real(2.5));
    assert_eq!(differ(&h.engine, &h.warnings()), 0);
    assert_eq!(h.get(root, "order"), Value::from("p2"));
    assert_eq!(h.engine.aot_stats().checked, 1);
}

/// `go()`, failing after its first write. A script calls a function that
/// names a way to make objects through the engine, which runs its compiled
/// code: here the name is in a text.
fn throws_after_a_write(f: &Frame<'_>) -> Result<Value, Stop> {
    let o = f.object(0, 0)?;
    let count = f.prop(o, COUNT_SET)?;
    f.set(o, count, Value::Real(5.0))?;
    Err(Stop::Thrown)
}

const CALLER: &str = r#"import QtQuick
Item {
    property Item target
    function tryGo() { try { target.go() } catch (e) { target.order = "caught" } }
}
"#;

#[test]
fn a_compiled_function_that_throws_throws_to_the_script_that_called_it() {
    let h = engine();
    h.engine.set_aot_check(false);
    h.files(&[("Main", MAIN), ("Caller", CALLER)]);
    register(&h, "Main", &[(16, throws_after_a_write)]).unwrap();
    let root = made(&h);
    let caller = h
        .engine
        .create_from_url("Caller", None, Vec::new())
        .unwrap();
    h.set(caller, "target", Value::Object(root));
    h.engine.invoke_by_name(caller, "tryGo", &[]).unwrap();
    assert_eq!(h.engine.aot_stats().thrown, 1);
    assert_eq!(h.num(root, "count"), 5.0);
    assert_eq!(h.get(root, "order"), Value::from("caught"));
}

/// `go()`, stopping after its first write where the script would go on:
/// on `null.x`, which compiled code leaves to the script.
fn stops_after_a_write(f: &Frame<'_>) -> Result<Value, Stop> {
    let o = f.object(0, 0)?;
    let count = f.prop(o, COUNT_SET)?;
    f.set(o, count, Value::Real(5.0))?;
    f.get(&Value::Null, "x")?;
    Ok(Value::Undefined)
}

#[test]
fn compiled_code_that_stops_after_a_write_has_made_nothing_and_the_script_runs_it_all() {
    let h = engine();
    h.engine.set_aot_check(false);
    h.files(&[("Main", MAIN), ("Caller", CALLER)]);
    register(&h, "Main", &[(16, stops_after_a_write)]).unwrap();
    let root = made(&h);
    let caller = h
        .engine
        .create_from_url("Caller", None, Vec::new())
        .unwrap();
    h.set(caller, "target", Value::Object(root));
    h.engine.invoke_by_name(caller, "tryGo", &[]).unwrap();
    let stats = h.engine.aot_stats();
    // Its write was held, never made: the script's run made both its own.
    assert_eq!((stats.fallbacks, stats.thrown), (1, 0), "{stats:?}");
    assert_eq!(h.num(root, "count"), 6.0);
    assert_eq!(h.get(root, "order"), Value::from(""));
}

/// A handler that emits, and writes a number as a text after it.
const WRITES_TEXT: &str = r#"import QtQuick
Item {
    id: root
    property int count: 0
    property real r: 0
    property string order: ""
    signal ping(int n)
    onRChanged: { ping(1); order = r }
    onCountChanged: { ping(1); order = count }
}
"#;

static WRITES_TEXT_PROPS: &[PropSite] = &[
    PropSite {
        name: "count",
        kind: Kind::Number,
        write: false,
    },
    PropSite {
        name: "r",
        kind: Kind::Number,
        write: false,
    },
    PropSite {
        name: "order",
        kind: Kind::String,
        write: true,
    },
];

fn tells_then_writes(f: &Frame<'_>, from: usize) -> Result<Value, Stop> {
    let o = f.object(0, 0)?;
    let ping = f.signal(o, 0)?;
    f.emit(o, ping, &[Value::Real(1.0)])?;
    let n = f.prop(o, from)?;
    let n = f.num(o, n)?;
    let order = f.prop(o, 2)?;
    f.set(o, order, Value::Real(n))?;
    Ok(Value::Undefined)
}

// The run ahead stops at the read after the emit, so the write is first
// seen by the run that counts, which cannot give way to the script any more.
#[test]
fn a_number_written_as_text_after_an_emit_is_the_text_a_script_writes() {
    let h = engine();
    h.engine.set_aot_check(false);
    h.files(&[("Main", WRITES_TEXT)]);
    register_sites(
        &h,
        "Main",
        WRITES_TEXT_PROPS,
        &[
            (8, |f| tells_then_writes(f, 1)),
            (9, |f| tells_then_writes(f, 0)),
        ],
    )
    .unwrap();
    let root = made(&h);
    h.set(root, "r", Value::Real(1_000_000.0));
    assert_eq!(h.get(root, "order"), Value::from("1e+06"));
    h.set(root, "count", Value::Int(1_000_000));
    assert_eq!(h.get(root, "order"), Value::from("1000000"));
    let stats = h.engine.aot_stats();
    assert_eq!((stats.runs, stats.fallbacks), (2, 0), "{stats:?}");
}

/// A handler that emits, and writes what a value's int member gives.
const WRITES_LENGTH: &str = r#"import QtQuick
Item {
    id: root
    property string name: ""
    property string order: ""
    signal ping(int n)
    onNameChanged: { ping(1); order = name.length * 250000 }
}
"#;

static WRITES_LENGTH_PROPS: &[PropSite] = &[
    PropSite {
        name: "name",
        kind: Kind::String,
        write: false,
    },
    PropSite {
        name: "order",
        kind: Kind::String,
        write: true,
    },
];

// A register holds every number as a double, and a length is an int still.
#[test]
fn a_length_written_as_text_after_an_emit_is_an_int_s_text() {
    let h = engine();
    h.engine.set_aot_check(false);
    h.files(&[("Main", WRITES_LENGTH)]);
    let code: Code = |f| {
        let o = f.object(0, 0)?;
        let ping = f.signal(o, 0)?;
        f.emit(o, ping, &[Value::Real(1.0)])?;
        let name = f.prop(o, 0)?;
        let name = Value::String(f.str(o, name)?);
        let length = f.get(&name, "length")?;
        let n = f.number(&length)?;
        let order = f.prop(o, 1)?;
        f.set(o, order, Value::Real(n * 250_000.0))?;
        Ok(Value::Undefined)
    };
    register_sites(&h, "Main", WRITES_LENGTH_PROPS, &[(7, code)]).unwrap();
    let root = made(&h);
    h.set(root, "name", Value::from("four"));
    assert_eq!(h.get(root, "order"), Value::from("1000000"));
    let stats = h.engine.aot_stats();
    assert_eq!((stats.runs, stats.fallbacks), (1, 0), "{stats:?}");
}

/// `MAIN` without what only QuickJS runs (its handlers), so that it loads
/// with QuickJS kept off; `go()` is on line 10.
const MAIN_WITHOUT_JS: &str = r#"import QtQuick
Item {
    id: root
    property int count: 0
    property real r: 0
    property int a: 0
    property int b: 0
    property string order: ""
    signal ping(int n)
    function go() { count = 5; count = 6; return "made by no createObject" }
}
"#;

// Without QuickJS a stop is handed to the lower tiers, and what they
// cannot run either is refused where it is written: the write held in
// the run ahead is never made on its own, so `count` is never the 5 of
// half the function.
#[test]
fn without_the_javascript_engine_a_stop_after_a_write_makes_nothing_and_is_named() {
    let h = engine();
    h.engine
        .set_without_js()
        .expect("nothing has started QuickJS yet");
    h.files(&[("Main", MAIN_WITHOUT_JS)]);
    register(&h, "Main", &[(10, stops_after_a_write)]).unwrap();
    let root = made(&h);
    h.engine.invoke_by_name(root, "go", &[]).unwrap();
    let stats = h.engine.aot_stats();
    assert_eq!((stats.fallbacks, stats.runs), (1, 0), "{stats:?}");
    let warnings = h.warnings();
    assert_eq!(h.num(root, "count"), 0.0, "{warnings:?}");
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("Main.qml:10:") && w.contains(ljos_engine::NEEDS_JS)),
        "{warnings:?}"
    );
}

/// `go()`, spinning for good.
fn spins(f: &Frame<'_>) -> Result<Value, Stop> {
    loop {
        f.tick()?;
    }
}

#[test]
fn compiled_code_that_spins_is_cut_off_and_reported_as_a_script_that_spins() {
    let h = engine();
    h.engine.set_aot_check(false);
    h.files(&[("Main", MAIN)]);
    register(&h, "Main", &[(16, spins)]).unwrap();
    let root = made(&h);
    h.engine
        .set_js_dispatch_budget(Duration::from_millis(5), Duration::from_millis(20))
        .unwrap();
    let _ = h.engine.invoke_by_name(root, "go", &[]);
    assert_eq!(h.engine.aot_stats().thrown, 1);
    assert!(
        h.engine
            .faults()
            .iter()
            .any(|r| matches!(r.fault, Fault::JsInterrupted { .. })),
        "{:?}",
        h.engine.faults()
    );
    // Cut off before anything ran: it is not given to the script to spin
    // once more.
    assert_eq!(h.num(root, "count"), 0.0);
}

const WALKED: &str = r#"import QtQuick
Item {
    id: root
    property int count: 0
    property list<real> history: [1, 2, 3]
    function walk() { for (const x of root.history) root.count = root.count + x }
}
"#;

/// `walk()` as `ljos_aot` writes it, its writes made in the loop or, with
/// `after`, once the loop is done.
fn walk_writing(f: &Frame<'_>, after: bool) -> Result<Value, Stop> {
    let root = f.param(0)?;
    let (history, look) = f.look(&root, "history")?;
    let mut total = 0.0;
    for x in f.items(&history)? {
        f.tick()?;
        f.still(look)?;
        total += f.number(&x)?;
        if !after {
            f.put(&root, "count", Value::Real(total))?;
        }
    }
    f.still(look)?;
    if after {
        f.put(&root, "count", Value::Real(total))?;
    }
    Ok(Value::Undefined)
}

fn without_js_walk(code: Code) -> (Harness, ObjectId) {
    let h = engine();
    h.engine
        .set_without_js()
        .expect("nothing has started QuickJS yet");
    h.files(&[("Main", WALKED)]);
    register_sites(&h, "Main", &[], &[(6, code)]).unwrap();
    let root = made(&h);
    h.engine.invoke_by_name(root, "walk", &[]).unwrap();
    (h, root)
}

// The script's loop reads the property's own list on each pass, which a
// write made in it may have changed: a loop over the copy that writes is
// the script's, and one that only reads runs compiled.
#[test]
fn a_loop_over_a_declared_list_that_writes_as_it_goes_is_left_to_the_script() {
    let (h, root) = without_js_walk(|f| walk_writing(f, false));
    let warnings = h.warnings();
    assert_eq!(h.num(root, "count"), 0.0, "{warnings:?}");
    assert_eq!(h.engine.aot_stats().fallbacks, 1, "{warnings:?}");
    let (h, root) = without_js_walk(|f| walk_writing(f, true));
    let warnings = h.warnings();
    assert_eq!(h.num(root, "count"), 6.0, "{warnings:?}");
    assert_eq!(h.engine.aot_stats().fallbacks, 0, "{warnings:?}");
}

const WAITER: &str = r#"import QtQuick
Item {
    id: root
    property bool running: true
    signal ping(int n)
    onPing: running = false
    function stop() { ping(0); while (running) {} }
}
"#;

static WAITER_PROPS: &[PropSite] = &[PropSite {
    name: "running",
    kind: Kind::Bool,
    write: false,
}];

/// `stop()`: it waits for what the handler of its own emit writes.
fn waits_on_its_handler(f: &Frame<'_>) -> Result<Value, Stop> {
    let o = f.object(0, 0)?;
    let ping = f.signal(o, 0)?;
    f.emit(o, ping, &[Value::Real(0.0)])?;
    let running = f.prop(o, 0)?;
    while f.bool(o, running)? {
        f.tick()?;
    }
    Ok(Value::Undefined)
}

// Held, the emit ran no handler: the run ahead stops at the read after it
// rather than wait on a `running` nothing it holds will change, and the
// real run, whose handler clears it, returns.
#[test]
fn compiled_code_that_waits_on_the_handler_of_its_own_emit_returns() {
    let h = engine();
    h.engine.set_aot_check(false);
    h.files(&[("Main", WAITER)]);
    register_sites(&h, "Main", WAITER_PROPS, &[(7, waits_on_its_handler)]).unwrap();
    let root = made(&h);
    h.engine
        .set_js_dispatch_budget(Duration::from_millis(5), Duration::from_millis(20))
        .unwrap();
    h.engine.invoke_by_name(root, "stop", &[]).unwrap();
    let stats = h.engine.aot_stats();
    assert_eq!((stats.runs, stats.thrown), (1, 0), "{stats:?}");
    assert_eq!(h.get(root, "running"), Value::Bool(false));
    assert!(h.engine.faults().is_empty(), "{:?}", h.engine.faults());
}

thread_local! {
    static SIGNS: Cell<[bool; 4]> = const { Cell::new([false; 4]) };
    static FOUND: Cell<Option<Result<bool, Stop>>> = const { Cell::new(None) };
}

fn negative(v: &Value) -> bool {
    matches!(v, Value::Real(r) if *r == 0.0 && r.is_sign_negative())
}

/// `twice`, looking at what the code made on the way: `-0` taken from an
/// array, a record, a `for of` and `Math.round`, then an array searched
/// for a record, which only the script can compare.
fn signs(f: &Frame<'_>) -> Result<Value, Stop> {
    let zero = Value::Real(-0.0);
    let indexed = f.index(&make::list([zero.clone()]), &Value::Real(0.0))?;
    let field = f.get(&make::record([("z", zero.clone())]), "z")?;
    let item = f.items(&make::list([zero]))?.remove(0);
    let rounded = f.builtin(ljos_ir::Builtin::MathRound, &[Value::Real(-0.4)])?;
    SIGNS.with(|s| {
        s.set([
            negative(&indexed),
            negative(&field),
            negative(&item),
            negative(&rounded),
        ])
    });
    let row = make::record([("a", Value::Real(1.0))]);
    let found = f.call(&make::list([row.clone()]), "includes", &[row], true);
    FOUND.with(|c| {
        c.set(Some(match found {
            Ok(Value::Bool(b)) => Ok(b),
            Ok(_) => Ok(false),
            Err(stop) => Err(stop),
        }))
    });
    Ok(Value::Real(0.0))
}

#[test]
fn a_minus_zero_the_code_made_keeps_its_sign_and_a_search_it_cannot_compare_is_the_scripts() {
    let h = engine();
    h.engine.set_aot_check(false);
    h.files(&[("Main", MAIN)]);
    register(&h, "Main", &[(11, signs)]).unwrap();
    let root = made(&h);
    assert_eq!(h.num(root, "twice"), 0.0);
    assert_eq!(SIGNS.with(Cell::get), [true; 4]);
    // Never `false`: whether the record is that one is not known here.
    assert_eq!(FOUND.with(Cell::get), Some(Err(Stop::Fallback)));
}

thread_local! {
    static RAN: Cell<u32> = const { Cell::new(0) };
}

/// `twice: count * 2`, counting its runs.
fn counted(f: &Frame<'_>) -> Result<Value, Stop> {
    RAN.with(|r| r.set(r.get() + 1));
    let o = f.object(0, 0)?;
    let count = f.prop(o, COUNT)?;
    Ok(Value::Real(f.num(o, count)? * 2.0))
}

#[test]
fn with_both_checks_on_compiled_code_runs_once_an_evaluation() {
    let h = engine();
    h.engine.set_aot_check(true);
    h.engine.set_tier1_check(true);
    h.files(&[("Main", MAIN)]);
    register(&h, "Main", &[(11, counted)]).unwrap();
    RAN.with(|r| r.set(0));
    let root = made(&h);
    assert_eq!(h.num(root, "twice"), 0.0);
    assert_eq!(RAN.with(Cell::get), 1);
    let stats = h.engine.aot_stats();
    assert_eq!((stats.runs, stats.checked), (1, 1), "{stats:?}");
    assert_eq!(differ(&h.engine, &h.warnings()), 0);
}

#[test]
fn code_for_a_file_that_already_ran_is_refused_and_says_why() {
    let h = engine();
    h.files(&[("Main", MAIN)]);
    register(&h, "Main", &[(11, counted)]).unwrap();
    let root = made(&h);
    assert_eq!(h.num(root, "twice"), 0.0);
    let err = register(&h, "Main", &[(9, negative_zero)]).unwrap_err();
    assert!(err.to_string().contains("Main.qml"), "{err}");
    assert!(err.to_string().contains("already"), "{err}");
}

const HOLDER: &str = r#"import QtQuick
Item {
    id: root
    property int count: 0
    property alias av: inner.v
    Item { id: inner; objectName: "inner"; property int v: 0 }
    onCountChanged: av = count
}
"#;

static ALIAS_PROPS: &[PropSite] = &[
    PropSite {
        name: "count",
        kind: Kind::Number,
        write: false,
    },
    PropSite {
        name: "v",
        kind: Kind::Number,
        write: true,
    },
];

/// `onCountChanged: av = count`, writing what the alias stands for: the
/// script writes the alias.
fn writes_through_an_alias(f: &Frame<'_>) -> Result<Value, Stop> {
    let root = f.object(0, 0)?;
    let inner = f.object(0, 1)?;
    let count = f.prop(root, 0)?;
    let v = f.prop(inner, 1)?;
    let n = f.num(root, count)?;
    f.set(inner, v, Value::Real(n))?;
    Ok(Value::Undefined)
}

#[test]
fn a_write_through_an_alias_is_compared_as_the_script_makes_it() {
    let h = engine();
    h.engine.set_aot_check(true);
    h.files(&[("Main", HOLDER)]);
    let file = h.engine.component_source().unwrap().load("Main").unwrap();
    let inner = file.components[0]
        .objects
        .iter()
        .position(|o| o.id.as_deref() == Some("inner"));
    assert_eq!(inner, Some(1));
    let mut exprs: Vec<Option<Code>> = vec![None; file.exprs.len()];
    let at = file.exprs.iter().position(|b| b.span.line == 7).unwrap();
    exprs[at] = Some(writes_through_an_alias);
    let compiled: &'static File = Box::leak(Box::new(File {
        name: "Main.qml",
        content: ljos_ir::aot::content_key(&file),
        context: "Main",
        texts: &[],
        props: ALIAS_PROPS,
        signals: &[],
        methods: &[],
        exprs: Box::leak(exprs.into_boxed_slice()),
        scripts: &[],
    }));
    h.engine
        .register_compiled(Box::leak(Box::new([compiled])))
        .unwrap();
    let root = made(&h);
    h.set(root, "count", Value::Int(4));
    let inner = h.find(root, "inner");
    assert_eq!(h.num(inner, "v"), 4.0);
    let stats = h.engine.aot_stats();
    assert_eq!(stats.checked, 1, "{stats:?}");
    assert_eq!(differ(&h.engine, &h.warnings()), 0);
}

const SHUT: &str = r#"import QtQuick
Item {
    id: root
    property int count: 0
    property int a: 0
    Item { id: inner; objectName: "inner"; property int v: 0 }
    onAChanged: inner.destroy()
    onCountChanged: { a = count; inner.v = count }
}
"#;

static SHUT_PROPS: &[PropSite] = &[
    PropSite {
        name: "count",
        kind: Kind::Number,
        write: false,
    },
    PropSite {
        name: "a",
        kind: Kind::Number,
        write: true,
    },
    PropSite {
        name: "v",
        kind: Kind::Number,
        write: true,
    },
];

/// `onCountChanged: { a = count; inner.v = count }`, `inner` looked up
/// before the write of `a` has its handler destroy it.
fn writes_after_a_destroy(f: &Frame<'_>) -> Result<Value, Stop> {
    let root = f.object(0, 0)?;
    let inner = f.object(0, 1)?;
    let count = f.prop(root, 0)?;
    let a = f.prop(root, 1)?;
    let v = f.prop(inner, 2)?;
    let n = f.num(root, count)?;
    f.set(root, a, Value::Real(n))?;
    f.set(inner, v, Value::Real(n))?;
    Ok(Value::Undefined)
}

// What compiled code looks up before its first effect stays what a
// script would find after it: a script destroys an object later, never
// in the middle of a handler.
#[test]
fn an_object_looked_up_before_an_effect_that_destroys_it_is_still_there() {
    for check in [true, false] {
        let h = engine();
        h.engine.set_aot_check(check);
        h.files(&[("Main", SHUT)]);
        register_sites(&h, "Main", SHUT_PROPS, &[(8, writes_after_a_destroy)]).unwrap();
        let root = made(&h);
        let inner = h.find(root, "inner");
        h.set(root, "count", Value::Int(3));
        assert_eq!(h.num(inner, "v"), 3.0, "check {check}");
        let stats = h.engine.aot_stats();
        assert_eq!(stats.runs, 1, "check {check}: {stats:?}");
        assert_eq!(stats.checked, u64::from(check), "{stats:?}");
        assert_eq!(differ(&h.engine, &h.warnings()), 0);
        assert!(h.engine.is_alive(inner));
        h.engine.process_deferred_deletes();
        assert!(!h.engine.is_alive(inner));
    }
}

/// Records inside lists and records: compiled code builds a record where
/// the script builds an object, whatever holds it. Each reads `on`, so it
/// is a binding of its own and not a literal folded as the file loads.
const RECORDS: &str = r#"import QtQuick
Item {
    signal ping(int n)
    property var rows: on ? [{ n: 1 }, { n: 2 }] : []
    property var held: on ? ({ rows: [{ n: 1 }], at: { n: 2 } }) : null
    property bool on: true
}
"#;

/// The one property RECORDS' and GETTERS' bindings read.
static ON_PROPS: &[PropSite] = &[PropSite {
    name: "on",
    kind: Kind::Bool,
    write: false,
}];

/// `on`, read as each binding reads it first: compiled code that skipped
/// the read would differ from the script on what it depends on.
fn on(f: &Frame<'_>) -> Result<bool, Stop> {
    let o = f.object(0, 0)?;
    let on = f.prop(o, 0)?;
    f.bool(o, on)
}

fn rows(f: &Frame<'_>) -> Result<Value, Stop> {
    if !on(f)? {
        return Ok(make::list([]));
    }
    Ok(make::list([
        make::record([("n", Value::Real(1.0))]),
        make::record([("n", Value::Real(2.0))]),
    ]))
}

fn held(f: &Frame<'_>) -> Result<Value, Stop> {
    if !on(f)? {
        return Ok(Value::Null);
    }
    Ok(make::record([
        (
            "rows",
            make::list([make::record([("n", Value::Real(1.0))])]),
        ),
        ("at", make::record([("n", Value::Real(2.0))])),
    ]))
}

/// `rows` with the second record's field wrong.
fn rows_wrong(f: &Frame<'_>) -> Result<Value, Stop> {
    if !on(f)? {
        return Ok(make::list([]));
    }
    Ok(make::list([
        make::record([("n", Value::Real(1.0))]),
        make::record([("n", Value::Real(3.0))]),
    ]))
}

/// The file made, and both bindings read: a binding runs when it is
/// first read.
fn records(code: &[(u32, Code)]) -> Harness {
    let h = engine();
    h.engine.set_aot_check(true);
    h.files(&[("Main", RECORDS)]);
    register_sites(&h, "Main", ON_PROPS, code).unwrap();
    let root = made(&h);
    h.get(root, "rows");
    h.get(root, "held");
    h
}

#[test]
fn records_in_lists_and_records_are_compared_by_their_entries() {
    let h = records(&[(4, rows), (5, held)]);
    assert_eq!(differ(&h.engine, &h.warnings()), 0);
    assert!(
        h.engine.aot_stats().checked >= 2,
        "{:?}",
        h.engine.aot_stats()
    );
}

#[test]
fn a_record_in_a_list_that_differs_is_a_mismatch() {
    let h = records(&[(4, rows_wrong)]);
    assert_eq!(differ(&h.engine, &h.warnings()), 1);
}

/// Values a script made whose fields only its own code can read: a getter
/// that counts its reads, and one that throws.
const GETTERS: &str = r#"import QtQuick
Item {
    id: root
    property int reads: 0
    property var trap: on ? ({ get n() { root.reads++; return 1 } }) : null
    property var boom: on ? [{ get n() { throw new Error("read on the way") } }] : []
    property bool on: true
}
"#;

fn one_record(f: &Frame<'_>) -> Result<Value, Stop> {
    if !on(f)? {
        return Ok(Value::Null);
    }
    Ok(make::record([("n", Value::Real(1.0))]))
}

fn records_in_a_list(f: &Frame<'_>) -> Result<Value, Stop> {
    if !on(f)? {
        return Ok(make::list([]));
    }
    Ok(make::list([make::record([("n", Value::Real(1.0))])]))
}

// The check compares once both runs have had their effects: reading the
// script's value then must run none of its code, or a getter would run
// once more than the app's own code runs it, and what it threw would be
// reported as the app's fault. What it cannot read so is not compared,
// and counted as such.
#[test]
fn a_value_the_check_cannot_read_without_running_the_script_is_not_compared() {
    let h = engine();
    h.engine.set_aot_check(true);
    h.files(&[("Main", GETTERS)]);
    register_sites(
        &h,
        "Main",
        ON_PROPS,
        &[(5, one_record), (6, records_in_a_list)],
    )
    .unwrap();
    let root = made(&h);
    // A binding runs when it is first read.
    h.get(root, "trap");
    h.get(root, "boom");
    assert_eq!(h.num(root, "reads"), 0.0, "the check ran a getter");
    let warnings = h.warnings();
    assert!(
        !warnings.iter().any(|w| w.contains("read on the way")),
        "{warnings:?}"
    );
    assert_eq!(differ(&h.engine, &warnings), 0);
    let stats = h.engine.aot_stats();
    assert_eq!((stats.inconclusive, stats.checked), (2, 0), "{stats:?}");
}

/// A string's methods compiled code runs as an array's, each against the
/// script's own answer. Counted in UTF-16 code units, as the standard
/// counts: `é` is one, `👍` two.
const TEXTS: &str = r#"import QtQuick
Item {
    property string tail: "héllo".slice(1)
    property string last: "héllo".slice(-2, 10)
    property real at: "héllo".indexOf("l", 3)
    property real none: "abc".indexOf("", 9)
    property bool has: "héllo".includes("z")
    property string joined: "hé".concat("llo", "!")
    property real from: "abcabc".indexOf("c", -5)
    property string half: "a👍".slice(0, 2)
}
"#;

macro_rules! text_call {
    ($name:ident, $text:literal, $method:literal, [$($arg:expr),*]) => {
        fn $name(f: &Frame<'_>) -> Result<Value, Stop> {
            f.call(&make::text($text), $method, &[$($arg),*], true)
        }
    };
}

text_call!(tail, "héllo", "slice", [Value::Real(1.0)]);
text_call!(
    last,
    "héllo",
    "slice",
    [Value::Real(-2.0), Value::Real(10.0)]
);
text_call!(at, "héllo", "indexOf", [make::text("l"), Value::Real(3.0)]);
text_call!(none, "abc", "indexOf", [make::text(""), Value::Real(9.0)]);
text_call!(has, "héllo", "includes", [make::text("z")]);
text_call!(joined, "hé", "concat", [make::text("llo"), make::text("!")]);
text_call!(
    from,
    "abcabc",
    "indexOf",
    [make::text("c"), Value::Real(-5.0)]
);
text_call!(half, "a👍", "slice", [Value::Real(0.0), Value::Real(2.0)]);

#[test]
fn a_strings_slice_index_of_includes_and_concat_run_compiled_as_the_script_runs_them() {
    let h = engine();
    h.engine.set_aot_check(true);
    h.files(&[("Main", TEXTS)]);
    register_sites(
        &h,
        "Main",
        &[],
        &[
            (3, tail),
            (4, last),
            (5, at),
            (6, none),
            (7, has),
            (8, joined),
            (9, from),
            (10, half),
        ],
    )
    .unwrap();
    let root = made(&h);
    assert_eq!(h.get(root, "tail"), Value::string("éllo"));
    assert_eq!(h.get(root, "last"), Value::string("lo"));
    assert_eq!(h.num(root, "at"), 3.0);
    assert_eq!(h.num(root, "none"), 3.0);
    assert_eq!(h.get(root, "has"), Value::Bool(false));
    assert_eq!(h.get(root, "joined"), Value::string("héllo!"));
    // A string's start is clamped, never taken from the end.
    assert_eq!(h.num(root, "from"), 2.0);
    // Half of a surrogate pair is no Rust string: the script makes it.
    h.get(root, "half");
    assert_eq!(differ(&h.engine, &h.warnings()), 0);
    let stats = h.engine.aot_stats();
    assert_eq!((stats.checked, stats.fallbacks), (7, 1), "{stats:?}");
}

const SPLITS: &str = r#"import QtQuick
Item {
    property var parts: "a,b,,c".split(",")
    property var units: "héy".split("")
    property var most: "a,b,c".split(",", 2)
    property var whole: "a,b".split()
    property var ends: ",a,".split(",")
    property var wide: "a--b---c".split("--")
    property var nothing: "".split(",")
    property var none: "".split("")
    property var halves: "a👍".split("")
    property var fewer: "a,b".split(",", -1)
}
"#;

text_call!(parts, "a,b,,c", "split", [make::text(",")]);
text_call!(units, "héy", "split", [make::text("")]);
text_call!(
    at_most,
    "a,b,c",
    "split",
    [make::text(","), Value::Real(2.0)]
);
text_call!(whole, "a,b", "split", []);
text_call!(ends, ",a,", "split", [make::text(",")]);
text_call!(wide, "a--b---c", "split", [make::text("--")]);
text_call!(nothing, "", "split", [make::text(",")]);
text_call!(no_units, "", "split", [make::text("")]);
text_call!(halves, "a👍", "split", [make::text("")]);
text_call!(fewer, "a,b", "split", [make::text(","), Value::Real(-1.0)]);

#[test]
fn a_strings_split_runs_compiled_as_the_script_runs_it() {
    let h = engine();
    h.engine.set_aot_check(true);
    h.files(&[("Main", SPLITS)]);
    register_sites(
        &h,
        "Main",
        &[],
        &[
            (3, parts),
            (4, units),
            (5, at_most),
            (6, whole),
            (7, ends),
            (8, wide),
            (9, nothing),
            (10, no_units),
            (11, halves),
            (12, fewer),
        ],
    )
    .unwrap();
    let root = made(&h);
    for name in [
        "parts", "units", "most", "whole", "ends", "wide", "nothing", "none", "halves", "fewer",
    ] {
        h.get(root, name);
    }
    assert_eq!(differ(&h.engine, &h.warnings()), 0);
    // Halves of a surrogate pair are no Rust strings, and a limit below
    // none is a number only the script makes: it runs those two.
    let stats = h.engine.aot_stats();
    assert_eq!((stats.checked, stats.fallbacks), (8, 2), "{stats:?}");
}

/// Members the object has not, as compiled code meets them.
const LACKING: &str = r#"import QtQuick
Item {
    id: root
    property bool lacks: root.nonesuch === undefined
    property bool has: "nonesuch" in root
    property bool own: "width" in root
}
"#;

fn lacks(f: &Frame<'_>) -> Result<Value, Stop> {
    let o = f.param(0)?;
    Ok(Value::Bool(f.get(&o, "nonesuch")? == Value::Undefined))
}

fn has_none(f: &Frame<'_>) -> Result<Value, Stop> {
    let o = f.param(0)?;
    Ok(Value::Bool(f.has(&o, &make::text("nonesuch"))?))
}

fn has_width(f: &Frame<'_>) -> Result<Value, Stop> {
    let o = f.param(0)?;
    Ok(Value::Bool(f.has(&o, &make::text("width"))?))
}

#[test]
fn a_member_an_object_lacks_is_undefined_to_compiled_code() {
    let h = engine();
    h.engine.set_aot_check(true);
    h.files(&[("Main", LACKING)]);
    register_sites(
        &h,
        "Main",
        &[],
        &[(4, lacks), (5, has_none), (6, has_width)],
    )
    .unwrap();
    let root = made(&h);
    assert_eq!(h.get(root, "lacks"), Value::Bool(true));
    assert_eq!(h.get(root, "has"), Value::Bool(false));
    assert_eq!(h.get(root, "own"), Value::Bool(true));
    assert_eq!(differ(&h.engine, &h.warnings()), 0);
    let stats = h.engine.aot_stats();
    assert_eq!((stats.checked, stats.fallbacks), (3, 0), "{stats:?}");
}

/// A declared list handed to a script module's function, with nothing but
/// compiled code to run it: `keep()` is on line 6.
const HANDED: &str = r#"import QtQuick
Item {
    id: root
    property int count: 0
    property list<real> history: [1, 2, 3]
    function keep() { root.history = root.history.slice(1) }
}
"#;

/// `keep()` as `ljos_aot` writes a call of a script module's function
/// that `root.history` is handed to: `back` is that function.
fn keep_with(
    f: &Frame<'_>,
    back: fn(&Frame<'_>, Value) -> Result<Value, Stop>,
) -> Result<Value, Stop> {
    let root = f.param(0)?;
    let mark = f.mark();
    let history = f.hand(&root, "history")?;
    let got = back(f, history)?;
    let got = f.handed_back(mark, got)?;
    f.put(&root, "history", got)?;
    Ok(Value::Undefined)
}

/// A function that makes a list of its own out of the one handed to it.
fn the_tail(f: &Frame<'_>) -> Result<Value, Stop> {
    keep_with(f, |f, history| {
        Ok(make::list([
            f.index(&history, &Value::Real(1.0))?,
            f.index(&history, &Value::Real(2.0))?,
        ]))
    })
}

/// One that gives back the list handed to it.
fn the_list_itself(f: &Frame<'_>) -> Result<Value, Stop> {
    keep_with(f, |_, history| Ok(history))
}

/// One that gives it back inside a list of its own.
fn the_list_inside(f: &Frame<'_>) -> Result<Value, Stop> {
    keep_with(f, |_, history| Ok(make::list([history])))
}

/// One that writes a property while it has the list.
fn a_write_while_handed(f: &Frame<'_>) -> Result<Value, Stop> {
    keep_with(f, |f, _| {
        let root = f.param(0)?;
        f.put(&root, "count", Value::Real(1.0))?;
        Ok(make::list([Value::Real(9.0)]))
    })
}

fn without_js_keep(code: Code) -> (Harness, ObjectId) {
    let h = engine();
    h.engine
        .set_without_js()
        .expect("nothing has started QuickJS yet");
    h.files(&[("Main", HANDED)]);
    register_sites(&h, "Main", &[], &[(6, code)]).unwrap();
    let root = made(&h);
    h.engine.invoke_by_name(root, "keep", &[]).unwrap();
    (h, root)
}

// A list is compared as it prints: `==` on values is change detection,
// to which a list is equal only to itself.
// A copy of the list is all the function sees: what it makes of it is
// what the script makes of the property's own list.
#[test]
fn a_declared_list_handed_to_a_script_function_runs_compiled_as_a_copy() {
    let (h, root) = without_js_keep(the_tail);
    let warnings = h.warnings();
    assert_eq!(
        format!("{:?}", h.get(root, "history")),
        "[2.0, 3.0]",
        "{warnings:?}"
    );
    assert_eq!(h.engine.aot_stats().fallbacks, 0, "{warnings:?}");
}

// Given back, the copy would be the property's own list to the script,
// and a write made while the function has it would show in that list:
// either way the call is the script's, which here is refused, whole.
#[test]
fn a_declared_list_handed_back_or_written_around_is_left_to_the_script() {
    for code in [the_list_itself, the_list_inside, a_write_while_handed] {
        let (h, root) = without_js_keep(code);
        let warnings = h.warnings();
        assert_eq!(
            format!("{:?}", h.get(root, "history")),
            "[1.0, 2.0, 3.0]",
            "{warnings:?}"
        );
        assert_eq!(h.num(root, "count"), 0.0, "{warnings:?}");
        assert_eq!(h.engine.aot_stats().fallbacks, 1, "{warnings:?}");
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("Main.qml:6:") && w.contains(ljos_engine::NEEDS_JS)),
            "{warnings:?}"
        );
    }
}

const RECUR: &str = r#"import QtQuick
Item {
    id: root
    property int deepest: 0
    function recur(n) { root.deepest = n; return root.recur(n + 1) }
}
"#;

/// `recur(n)`, calling itself for good.
fn recurs(f: &Frame<'_>) -> Result<Value, Stop> {
    let root = f.param(0)?;
    let n = f.number(&f.argv(0))?;
    f.put(&root, "deepest", Value::Real(n))?;
    f.call(&root, "recur", &[Value::Real(n + 1.0)], true)
}

// Each call of its own is a native frame: deep enough, the next throws as
// a script past its stack throws, and every call it is inside throws on.
#[test]
fn compiled_code_that_calls_itself_for_good_throws_before_the_stack_runs_out() {
    let h = engine();
    h.engine
        .set_without_js()
        .expect("nothing has started QuickJS yet");
    h.files(&[("Main", RECUR)]);
    register_sites(&h, "Main", &[], &[(5, recurs)]).unwrap();
    let root = made(&h);
    let _ = h.engine.invoke_by_name(root, "recur", &[Value::Real(0.0)]);
    let warnings = h.warnings();
    assert_eq!(h.num(root, "deepest"), 31.0, "{warnings:?}");
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("Main.qml:5:") && w.contains("32 calls deep")),
        "{warnings:?}"
    );
}

/// A text made of a colour, which compiled code leaves to the script,
/// after a call that gives the colour: in a binding, a function and a
/// handler. `counted` counts how often it was called.
const ASKS: &str = r#"import QtQuick
Item {
    id: root
    property real given: 0
    property int calls: 0
    property string said: ""
    property string bound: "is " + root.tint(root.given)
    function tint(n) { return Qt.rgba(n, 0, 0, 1) }
    function counted(n) { root.calls++; return root.tint(n) }
    function say(n) { return "is " + root.counted(n) }
    onGivenChanged: { root.said = "is " + root.counted(root.given) }
}
"#;

fn is_colour(f: &Frame<'_>, function: &str, n: &Value) -> Result<Value, Stop> {
    let root = f.param(0)?;
    let colour = f.call(&root, function, std::slice::from_ref(n), true)?;
    f.bin(BinaryOp::Add, &make::text("is "), &colour)
}

fn bound(f: &Frame<'_>) -> Result<Value, Stop> {
    let n = f.get(&f.param(0)?, "given")?;
    is_colour(f, "tint", &n)
}

fn say(f: &Frame<'_>) -> Result<Value, Stop> {
    is_colour(f, "counted", &f.argv(0))
}

fn on_given(f: &Frame<'_>) -> Result<Value, Stop> {
    let root = f.param(0)?;
    let n = f.get(&root, "given")?;
    let said = is_colour(f, "counted", &n)?;
    f.put(&root, "said", said)?;
    Ok(Value::Undefined)
}

// What a call gives is not known before it is made, so the run ahead says
// nothing of what comes after: the script does that, and what was called
// is called once (issue #1720).
#[test]
fn what_compiled_code_cannot_do_with_what_a_call_gave_the_script_does() {
    let h = engine();
    h.engine.set_aot_check(false);
    h.files(&[("Main", ASKS)]);
    register_sites(&h, "Main", &[], &[(7, bound), (10, say), (11, on_given)]).unwrap();
    let root = made(&h);
    assert_eq!(h.get(root, "bound"), Value::from("is #000000"));

    let said = h.engine.invoke_by_name(root, "say", &[Value::Real(1.0)]);
    assert_eq!(said.unwrap(), Value::from("is #ff0000"));
    assert_eq!(h.num(root, "calls"), 1.0);

    h.set(root, "given", Value::Real(1.0));
    assert_eq!(h.get(root, "said"), Value::from("is #ff0000"));
    assert_eq!(h.num(root, "calls"), 2.0);
    // Its binding, which the script evaluated, still follows what it read.
    assert_eq!(h.get(root, "bound"), Value::from("is #ff0000"));

    let stats = h.engine.aot_stats();
    assert_eq!((stats.runs, stats.thrown), (0, 0), "{stats:?}");
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// A property's declaration, by the kind of value it holds.
const KINDS: &[(&str, &str)] = &[
    ("int", "property int v: 3"),
    ("real", "property real v: 1.5"),
    ("bool", "property bool v: true"),
    ("text", "property string v: \"a\""),
    ("no text", "property string v: \"\""),
    ("color", "property color v: \"#336699\""),
    ("clear color", "property color v: \"#80336699\""),
    ("url", "property url v: \"http://example.org/a\""),
    ("point", "property point v: Qt.point(1, 2)"),
    ("size", "property size v: Qt.size(3, 4)"),
    ("rect", "property rect v: Qt.rect(1, 2, 3, 4)"),
    ("vector", "property vector3d v: Qt.vector3d(1, 2, 3)"),
    (
        "font",
        "property font v: Qt.font({ family: \"Arial\", pixelSize: 12 })",
    ),
    ("date", "property date v: new Date(0)"),
    ("list", "property var v: [1, 2]"),
    ("empty list", "property var v: []"),
    ("record", "property var v: ({ a: 1 })"),
    ("own text", "property var v: ({ toString: () => \"mine\" })"),
    ("null", "property var v: null"),
    ("undefined", "property var v: undefined"),
];

/// What the functions of [`OPERATIONS`] do before they read `root.v`: write,
/// call a function only the script has, or emit.
const BEFORE: [(&str, &str); 3] = [
    ("a write", "root.count = root.count + 1"),
    ("a call", "root.bump()"),
    ("an emit", "root.told()"),
];

fn before(f: &Frame<'_>, root: &Value, kind: usize) -> Result<(), Stop> {
    match kind {
        0 => {
            let n = f.get(root, "count")?;
            let n = f.bin(BinaryOp::Add, &n, &Value::Real(1.0))?;
            f.put(root, "count", n)
        }
        1 => f.call(root, "bump", &[], false).map(drop),
        _ => f.call(root, "told", &[], false).map(drop),
    }
}

/// What a function does with `root.v` after one of [`BEFORE`]: the name,
/// the script, and the same as `ljos_aot` writes it.
macro_rules! operations {
    ($($name:ident: $script:literal => |$f:ident, $v:ident| $code:expr;)*) => {
        $(fn $name<const BEFORE: usize>(f: &Frame<'_>) -> Result<Value, Stop> {
            let root = f.param(0)?;
            before(f, &root, BEFORE)?;
            let ($f, $v) = (f, f.get(&root, "v")?);
            f.put(&root, "out", $code)?;
            Ok(Value::Undefined)
        })*
        const OPERATIONS: &[(&str, &str, [Code; 3])] =
            &[$((stringify!($name), $script, [$name::<0>, $name::<1>, $name::<2>])),*];
    };
}

operations! {
    text_plus: "\"t\" + root.v" => |f, v| f.bin(BinaryOp::Add, &make::text("t"), &v)?;
    plus_text: "root.v + \"t\"" => |f, v| f.bin(BinaryOp::Add, &v, &make::text("t"))?;
    template: "`<${root.v}>`" => |f, v| f.concat(&[make::text("<"), v, make::text(">")])?;
    plus_number: "root.v + 1" => |f, v| f.bin(BinaryOp::Add, &v, &Value::Real(1.0))?;
    minus: "root.v - 1" => |f, v| f.bin(BinaryOp::Sub, &v, &Value::Real(1.0))?;
    negated: "-root.v" => |f, v| f.unary(UnaryOp::Neg, &v)?;
    less: "root.v < 2" => |f, v| f.bin(BinaryOp::Lt, &v, &Value::Real(2.0))?;
    less_text: "root.v < \"b\"" => |f, v| f.bin(BinaryOp::Lt, &v, &make::text("b"))?;
    loose: "root.v == \"#336699\"" => |f, v| Value::Bool(f.eq(&v, &make::text("#336699"), false)?);
    strict: "root.v === \"#336699\"" => |f, v| Value::Bool(f.eq(&v, &make::text("#336699"), true)?);
    not: "!root.v" => |_f, v| Value::Bool(!make::truthy(&v));
    as_text: "String(root.v)" => |f, v| f.builtin(Builtin::String, &[v])?;
    as_number: "Number(root.v)" => |f, v| f.builtin(Builtin::Number, &[v])?;
    most: "Math.max(root.v, 0)" => |f, v| f.builtin(Builtin::MathMax, &[v, Value::Real(0.0)])?;
}

/// The functions of [`OPERATIONS`] over one kind of value, one a line from
/// line [`FIRST_OPERATION`].
fn kind_source(declared: &str, before: usize) -> String {
    let before = BEFORE[before].1;
    let mut source = format!(
        "import QtQuick\nItem {{\n    id: root\n    property int count: 0\n    property var out: \"unset\"\n    {declared}\n"
    );
    for (name, script, _) in OPERATIONS {
        source.push_str(&format!(
            "    function {name}() {{ {before}; root.out = {script} }}\n"
        ));
    }
    source.push_str(
        "    function bump() { root.count = root.count + 1 }\n    signal told()\n    onTold: root.bump()\n}\n",
    );
    source
}
const FIRST_OPERATION: u32 = 7;

/// A value so that two print alike only when a script could not tell them
/// apart: a whole number is one whichever way it is kept.
fn told(v: &Value) -> String {
    match v {
        Value::Bool(b) => format!("bool {b}"),
        v => v
            .as_number()
            .map_or_else(|| format!("{v:?}"), |n| format!("number {n:?}")),
    }
}

/// What each operation gives over one kind of value, and how often it wrote.
fn answers(
    declared: &str,
    before: usize,
    compiled: bool,
) -> (Vec<(String, f64)>, ljos_engine::aot::AotStats, Vec<String>) {
    let h = engine();
    // As a release build runs it: the cross-check would hide a stop.
    h.engine.set_aot_check(false);
    h.files(&[("Main", &kind_source(declared, before))]);
    if compiled {
        let code: Vec<(u32, Code)> = (FIRST_OPERATION..)
            .zip(OPERATIONS)
            .map(|(line, (.., c))| (line, c[before]))
            .collect();
        register_sites(&h, "Main", &[], &code).unwrap();
    }
    let root = made(&h);
    let given = OPERATIONS
        .iter()
        .map(|(name, ..)| {
            h.set(root, "count", Value::Int(0));
            h.set(root, "out", Value::from("unset"));
            h.engine.invoke_by_name(root, name, &[]).unwrap();
            (told(&h.get(root, "out")), h.num(root, "count"))
        })
        .collect();
    (given, h.engine.aot_stats(), h.warnings())
}

// An operation compiled code has no answer for is the script's, whatever
// the code did before it, and what it did is done once.
#[test]
fn every_kind_of_value_goes_through_every_operation_as_the_script_takes_it() {
    let mut wrong = Vec::new();
    for (at, (before, _)) in BEFORE.iter().enumerate() {
        for (kind, declared) in KINDS {
            let (script, ..) = answers(declared, at, false);
            let (code, stats, warnings) = answers(declared, at, true);
            for (((name, ..), script), code) in OPERATIONS.iter().zip(&script).zip(&code) {
                if script != code || code.1 != 1.0 {
                    wrong.push(format!(
                        "{kind} {name} after {before}: the script gives {script:?}, compiled code {code:?}"
                    ));
                }
            }
            if stats.thrown != 0 {
                wrong.push(format!("{kind} after {before}: {stats:?} {warnings:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// `quiet` has nothing that depends on it; `count` has a handler, and a
/// binding that `out` is made of.
const READS_ON: &str = r##"import QtQuick
Item {
    id: root
    property int quiet: 0
    property int count: 0
    property int other: 3
    property int twice: root.count * 2
    property int heard: 0
    property var out: 0
    onCountChanged: root.heard = root.heard + 1
    function still() { root.quiet = 5; root.out = root.quiet + root.other }
    function moved() { root.count = 5; root.out = root.count + root.twice }
    property string bound: { if (!root.on) return ""; root.told(); return "is " + root.shade }
    property color shade: "#336699"
    property bool on: false
    property int asked: 0
    signal told()
    onTold: root.asked = root.asked + 1
}
"##;

fn writes_and_adds(f: &Frame<'_>, written: &str, other: &str) -> Result<Value, Stop> {
    let root = f.param(0)?;
    f.put(&root, written, Value::Real(5.0))?;
    let (a, b) = (f.get(&root, written)?, f.get(&root, other)?);
    f.put(&root, "out", f.bin(BinaryOp::Add, &a, &b)?)?;
    Ok(Value::Undefined)
}

fn tells_and_joins(f: &Frame<'_>) -> Result<Value, Stop> {
    let root = f.param(0)?;
    if !make::truthy(&f.get(&root, "on")?) {
        return Ok(make::text(""));
    }
    f.call(&root, "told", &[], false)?;
    let shade = f.get(&root, "shade")?;
    f.bin(BinaryOp::Add, &make::text("is "), &shade)
}

fn reads_on() -> (Harness, ObjectId) {
    let h = engine();
    h.engine.set_aot_check(false);
    h.files(&[("Main", READS_ON)]);
    let code: [(u32, Code); 3] = [
        (11, |f| writes_and_adds(f, "quiet", "other")),
        (12, |f| writes_and_adds(f, "count", "twice")),
        (13, tells_and_joins),
    ];
    register_sites(&h, "Main", &[], &code).unwrap();
    let root = made(&h);
    (h, root)
}

// Code goes on past a write that changes the property and nothing else;
// what follows from any other is only there once it is made.
#[test]
fn compiled_code_reads_on_after_a_write_nothing_follows_from() {
    let (h, root) = reads_on();
    let before = h.engine.aot_stats();
    h.engine.invoke_by_name(root, "still", &[]).unwrap();
    assert_eq!(h.num(root, "out"), 8.0);
    let still = h.engine.aot_stats();
    assert_eq!(
        (still.runs, still.fallbacks),
        (before.runs + 1, before.fallbacks),
        "{still:?}"
    );
    h.engine.invoke_by_name(root, "moved", &[]).unwrap();
    assert_eq!((h.num(root, "out"), h.num(root, "heard")), (15.0, 1.0));
    let moved = h.engine.aot_stats();
    assert_eq!(
        (moved.runs, moved.fallbacks, moved.thrown),
        (still.runs, still.fallbacks + 1, 0),
        "{moved:?}"
    );
}

// A binding that emits and then has to be the script's emits once.
#[test]
fn a_binding_that_emits_and_goes_to_the_script_emits_once() {
    let (h, root) = reads_on();
    assert_eq!(h.get(root, "bound"), Value::from(""));
    h.set(root, "on", Value::Bool(true));
    assert_eq!(h.get(root, "bound"), Value::from("is #336699"));
    assert_eq!(h.num(root, "asked"), 1.0, "{:?}", h.warnings());
    assert_eq!(h.engine.aot_stats().thrown, 0, "{:?}", h.warnings());
}

/// A native type with a method that changes something and one that only
/// looks something up, under a name the compiler knows.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "Text", extends = QtObject)]
struct Till {
    #[ljos(base)]
    base: QtObject,
    /// How often `take` was called.
    #[ljos(skip)]
    taken: Cell<u32>,
    /// How often `peek` was, which nothing tells a program.
    #[ljos(skip)]
    looks: Cell<u32>,
}

#[ljos_impl]
impl Till {
    #[ljos(invokable)]
    fn take(&self) -> f64 {
        self.taken.set(self.taken.get() + 1);
        f64::from(self.taken.get())
    }

    #[ljos(invokable, reads_only)]
    fn peek(&self) -> f64 {
        self.looks.set(self.looks.get() + 1);
        7.0
    }
}

/// `scripted` has no compiled code, and compiled code cannot join a colour
/// to a text.
const TILL: &str = r##"import QtQuick

Item {
    id: root
    property var till: Text {}
    property color shade: "#336699"
    property int count: 0
    property bool on: false
    property string took: !root.on ? "" : "is " + root.till.take() + root.shade
    property string asked: !root.on ? "" : "is " + root.scripted() + root.shade
    property real seen: !root.on ? 0 : root.till.peek() + 1
    property string told: !root.on ? "" : "is " + root.till.peek() + root.shade
    function scripted() { return root.till.take() }
    function after() { root.count = 1; return root.till.peek() }
    property Component box: Component { Item { objectName: "made"; property int n: 1; property var more } }
    function make() { root.box.createObject(root, { n: 5, more: { list: [1, 2] } }) }
}
"##;

/// `"is " + v + root.shade`.
fn with_shade(f: &Frame<'_>, v: &Value) -> Result<Value, Stop> {
    let said = f.bin(BinaryOp::Add, &make::text("is "), v)?;
    f.bin(BinaryOp::Add, &said, &f.get(&f.param(0)?, "shade")?)
}

/// What `name` of the till gives.
fn of_till(f: &Frame<'_>, name: &str) -> Result<Value, Stop> {
    let till = f.get(&f.param(0)?, "till")?;
    f.call(&till, name, &[], true)
}

fn off(f: &Frame<'_>) -> Result<bool, Stop> {
    Ok(!make::truthy(&f.get(&f.param(0)?, "on")?))
}

fn took(f: &Frame<'_>) -> Result<Value, Stop> {
    if off(f)? {
        return Ok(make::text(""));
    }
    with_shade(f, &of_till(f, "take")?)
}

fn asked(f: &Frame<'_>) -> Result<Value, Stop> {
    if off(f)? {
        return Ok(make::text(""));
    }
    with_shade(f, &f.call(&f.param(0)?, "scripted", &[], true)?)
}

fn seen(f: &Frame<'_>) -> Result<Value, Stop> {
    if off(f)? {
        return Ok(Value::Real(0.0));
    }
    f.bin(BinaryOp::Add, &of_till(f, "peek")?, &Value::Real(1.0))
}

fn asks_told(f: &Frame<'_>) -> Result<Value, Stop> {
    if off(f)? {
        return Ok(make::text(""));
    }
    with_shade(f, &of_till(f, "peek")?)
}

fn after(f: &Frame<'_>) -> Result<Value, Stop> {
    f.put(&f.param(0)?, "count", Value::Real(1.0))?;
    of_till(f, "peek")
}

fn makes(f: &Frame<'_>) -> Result<Value, Stop> {
    let root = f.param(0)?;
    let list = make::list([Value::Real(1.0), Value::Real(2.0)]);
    let given = make::record([
        ("n", Value::Real(5.0)),
        ("more", make::record([("list", list)])),
    ]);
    let made = f.get(&root, "box")?;
    f.call(&made, "createObject", &[root, given], false)?;
    Ok(Value::Undefined)
}

fn till(line: u32, code: Code) -> (Harness, ObjectId, ObjectId) {
    let h = engine();
    h.engine.set_aot_check(false);
    h.engine
        .register_module(ljos_engine::module!("QtQuick" 2.0 => [Till]));
    h.files(&[("Main", TILL)]);
    register_sites(&h, "Main", &[], &[(line, code)]).unwrap();
    let root = made(&h);
    let Value::Object(till) = h.get(root, "till") else {
        panic!("the Till is made: {:?}", h.warnings());
    };
    (h, root, till)
}

// What such a method gives is not known without what it does, so the
// binding is the script's before the method is called.
#[test]
fn a_binding_the_script_takes_over_calls_a_native_method_once() {
    for (line, code, name) in [(9, took as Code, "took"), (10, asked as Code, "asked")] {
        let (h, root, till) = till(line, code);
        h.set(root, "on", Value::Bool(true));
        // One of the two is compiled, and either may run first.
        let mut said =
            [h.get(root, "took"), h.get(root, "asked")].map(|v| v.to_js_string().to_string());
        said.sort();
        assert_eq!(said, ["is 1#336699", "is 2#336699"], "{name}");
        let taken = h.engine.with::<Till, _>(till, |t| t.taken.get()).unwrap();
        assert_eq!(taken, 2, "{name}: {:?}", h.warnings());
        let stats = h.engine.aot_stats();
        assert_eq!((stats.fallbacks, stats.thrown), (1, 0), "{name}: {stats:?}");
    }
}

#[test]
fn compiled_code_goes_on_with_what_a_method_that_only_reads_gives() {
    let (h, root, till) = till(11, seen);
    h.set(root, "on", Value::Bool(true));
    assert_eq!(h.num(root, "seen"), 8.0);
    let stats = h.engine.aot_stats();
    assert_eq!((stats.fallbacks, stats.thrown), (0, 0), "{stats:?}");
    // `told` is the script's here.
    h.get(root, "told");
    let looks = h.engine.with::<Till, _>(till, |t| t.looks.get()).unwrap();
    assert_eq!(looks, 2, "{:?}", h.warnings());
}

// It may be asked again: that is what `reads_only` says of it.
#[test]
fn what_a_method_that_only_reads_gives_can_still_lead_to_the_script() {
    let (h, root, _) = till(12, asks_told);
    h.set(root, "on", Value::Bool(true));
    assert_eq!(h.get(root, "told"), Value::from("is 7#336699"));
    let stats = h.engine.aot_stats();
    assert_eq!((stats.fallbacks, stats.thrown), (1, 0), "{stats:?}");
}

// It would look at what the write, held back, has not made yet.
#[test]
fn a_method_that_only_reads_is_the_scripts_to_call_after_a_write() {
    let (h, root, till) = till(14, after);
    let gave = h.engine.invoke_by_name(root, "after", &[]).unwrap();
    assert_eq!((gave.to_number(), h.num(root, "count")), (7.0, 1.0));
    assert_eq!(h.engine.aot_stats().fallbacks, 1);
    let looks = h.engine.with::<Till, _>(till, |t| t.looks.get()).unwrap();
    assert_eq!(looks, 1);
}

#[test]
fn a_record_gives_a_made_object_its_properties() {
    let (h, root, _) = till(16, makes);
    h.engine.invoke_by_name(root, "make", &[]).unwrap();
    assert_eq!(h.engine.aot_stats().fallbacks, 0, "{:?}", h.warnings());
    let made = h.find(root, "made");
    assert_eq!(h.num(made, "n"), 5.0);
    let more = h.get(made, "more");
    let list = h
        .engine
        .js_member(&more, "list")
        .map(|l| h.engine.plain(&l));
    let Some(Value::List(list)) = list else {
        panic!("the list is there: {more:?}");
    };
    assert_eq!(
        list.iter().map(Value::to_number).collect::<Vec<_>>(),
        [1.0, 2.0]
    );
}
