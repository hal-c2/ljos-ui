//! Whose memory the runtime's own work takes, when a host counts the app's
//! work in an App scope (`ljos_runtime::counting_alloc`'s rule): every kind
//! of it is the runtime's, so a budget that holds the runtime leaves none of
//! it out. The memory gate (`mise run check:memory`) counts this way.
//!
//! No test harness: the counts are the whole program's, and what the
//! harness's threads allocate would be counted as the runtime's. `main`
//! speaks the part of libtest's command line that runners use (`--list
//! --format terse`, `--exact <name>`, a name filter), so `cargo nextest` runs
//! each kind in a process of its own and `cargo test` runs them all in one.

#[path = "it/support/mod.rs"]
mod support;

use std::alloc::System;
use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use ljos_engine::Value;
use ljos_engine::aot::{Code, File, Frame, Kind, PropSite, Stop};
use ljos_runtime::{AllocTag, CountingAlloc};

#[global_allocator]
static ALLOC: CountingAlloc<System> = CountingAlloc::new(System);

/// What the runtime's work under test allocates, large enough that nothing
/// else in the step could hide it.
const LARGE: usize = 64 * 1024;

const SMALL: &str = "import QtQuick\nItem {\n    width: 10\n    height: width * 2\n}\n";

/// `SMALL` with an inline component it never makes: a file larger by what
/// the loaded program holds, with the same objects.
fn big() -> String {
    let props: String = (0..200)
        .map(|i| format!("        property int unused{i}: {i}\n"))
        .collect();
    format!(
        "import QtQuick\nItem {{\n    width: 10\n    height: width * 2\n    component Unused: Item {{\n{props}    }}\n}}\n"
    )
}

/// What `f`, run in an App scope, left live on each side and the most the
/// app had live over what it had before.
#[derive(Debug, PartialEq, Eq)]
struct Charged {
    app: isize,
    runtime: isize,
    app_peak: usize,
}

fn in_app_scope(f: impl FnOnce()) -> Charged {
    let before = ALLOC.stats();
    ALLOC.reset_high_water();
    ALLOC.tagged(AllocTag::App, f);
    let after = ALLOC.stats();
    Charged {
        app: after.app.live as isize - before.app.live as isize,
        runtime: after.runtime.live as isize - before.runtime.live as isize,
        app_peak: after.app.high_water - before.app.live,
    }
}

/// Makes `Main` from `source` on a fresh engine, in an App scope.
fn make(source: &str, compiled: Option<fn(&support::Harness)>) -> Charged {
    make_seeing(source, compiled).0
}

/// As [`make`], with what compiled code did, for a report.
fn make_seeing(source: &str, compiled: Option<fn(&support::Harness)>) -> (Charged, String) {
    let h = support::engine();
    h.files(&[("Main", source)]);
    if let Some(register) = compiled {
        register(&h);
    }
    let mut h_was = Value::Undefined;
    let charged = in_app_scope(|| {
        let root = h
            .engine
            .create_from_url("Main", None, Vec::new())
            .expect("Main makes");
        // A binding runs when it is first read.
        if compiled.is_some() {
            h_was = h.engine.read_by_name(root, "h");
        }
    });
    let aot = format!("h was {h_was:?}, {:?}", h.engine.aot_stats());
    drop(h);
    (charged, aot)
}

/// Loading: the file, the loader's cache and the types it declares are the
/// runtime's, so the app is charged for its objects alone, whatever the
/// file's size.
fn loading() -> Result<(), String> {
    // Whatever is made once per process (interned names) is made here.
    make(SMALL, None);
    let small = make(SMALL, None);
    let big = make(&big(), None);
    if small.app != big.app || small.app_peak != big.app_peak {
        return Err(format!(
            "the same objects cost the app more from a larger file: {small:?} against {big:?}"
        ));
    }
    if big.runtime <= small.runtime {
        return Err(format!(
            "the larger file was charged to no one: {small:?} against {big:?}"
        ));
    }
    Ok(())
}

/// A file whose binding only compiled code runs here: tier 0 takes a
/// one-line `return` before compiled code is asked.
const BLOCK: &str = "import QtQuick\nItem {\n    property real w: 10\n    property real h: { const x = w; return x * 2 }\n}\n";

/// `BLOCK`'s `h`, compiled.
fn doubled(f: &Frame<'_>) -> Result<Value, Stop> {
    let root = f.object(0, 0)?;
    let w = f.prop(root, 0)?;
    Ok(Value::Real(f.num(root, w)? * 2.0))
}

/// Registers `Main` compiled, its one expression run by `doubled` and its
/// table of property sites `sites` long.
fn register(h: &support::Harness, sites: usize) {
    let file = h.engine.component_source().unwrap().load("Main").unwrap();
    let mut exprs: Vec<Option<Code>> = vec![None; file.exprs.len()];
    let Some(height) = file.exprs.iter().position(|b| b.span.line == 4) else {
        panic!("no expression on BLOCK's line 4");
    };
    exprs[height] = Some(doubled);
    let props: Vec<PropSite> = (0..sites)
        .map(|_| PropSite {
            name: "w",
            kind: Kind::Number,
            write: false,
        })
        .collect();
    let compiled: &'static File = Box::leak(Box::new(File {
        name: "Main.qml",
        content: ljos_ir::aot::content_key(&file),
        context: "Main",
        texts: &[],
        props: props.leak(),
        signals: &[],
        methods: &[],
        exprs: exprs.leak(),
        scripts: &[],
    }));
    h.engine
        .register_compiled(Box::leak(Box::new([compiled])))
        .expect("the compiled file registers");
}

/// Compiled code's tables, linked and filled when the code first runs:
/// the same code with a larger table costs the app nothing more.
fn compiled() -> Result<(), String> {
    make(BLOCK, Some(|h| register(h, 1)));
    let (one, _) = make_seeing(BLOCK, Some(|h| register(h, 1)));
    let (many, aot) = make_seeing(BLOCK, Some(|h| register(h, 512)));
    if one.app != many.app || one.app_peak != many.app_peak {
        return Err(format!(
            "compiled code's tables were charged to the app: {one:?} against {many:?}"
        ));
    }
    if many.runtime <= one.runtime {
        return Err(format!(
            "the larger table was charged to no one, so the code was not linked ({aot}): {one:?} against {many:?}"
        ));
    }
    Ok(())
}

/// A subscriber (a painter's effect, a watch) set off by the app's write.
fn subscribers() -> Result<(), String> {
    let h = support::engine();
    let root = h.load(SMALL);
    let kept: Rc<RefCell<Vec<Vec<u8>>>> = Rc::default();
    let into = kept.clone();
    h.engine
        .effect(move |e| {
            let w = e.read_by_name(root, "width").to_number();
            into.borrow_mut().push(vec![w as u8; LARGE]);
        })
        .expect("an effect");
    let into = kept.clone();
    h.engine
        .watch(root, support::Item::HEIGHT.index, move |_, v| {
            into.borrow_mut().push(vec![v.to_number() as u8; LARGE]);
        })
        .expect("a watch");
    let charged = in_app_scope(|| {
        h.engine.batch(|| h.set(root, "width", Value::from(11.0)));
    });
    if kept.borrow().len() != 3 {
        return Err(format!(
            "the effect and the watch ran {} times, not 3",
            kept.borrow().len()
        ));
    }
    if charged.app_peak >= LARGE || charged.runtime < 2 * LARGE as isize {
        return Err(format!(
            "what an effect and a watch keep was charged to the app: {charged:?}"
        ));
    }
    Ok(())
}

/// Timers and calls armed in the app's work.
fn timers() -> Result<(), String> {
    let h = support::engine();
    let at = h.engine.now() + Duration::from_secs(1);
    let charged = in_app_scope(|| {
        for _ in 0..256 {
            h.engine.call_at(at, |_| {});
        }
    });
    if charged.app != 0 || charged.app_peak != 0 || charged.runtime <= 0 {
        return Err(format!(
            "the timers' schedule was charged to the app: {charged:?}"
        ));
    }
    Ok(())
}

/// One kind's check: what was charged wrongly, if anything.
type Check = fn() -> Result<(), String>;

const KINDS: [(&str, Check); 4] = [
    ("loading", loading),
    ("compiled_code", compiled),
    ("subscribers", subscribers),
    ("timers", timers),
];

/// What the runner asked for, from libtest's arguments. Others (`--nocapture`,
/// `--quiet`, `--test-threads`, ...) change nothing for four checks run in
/// order on one thread.
#[derive(Default)]
struct Asked {
    list: bool,
    /// Only the ignored tests, of which there are none.
    ignored: bool,
    exact: bool,
    filters: Vec<String>,
    skip: Vec<String>,
}

impl Asked {
    fn from_args(mut args: impl Iterator<Item = String>) -> Self {
        let mut asked = Self::default();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--list" => asked.list = true,
                "--ignored" => asked.ignored = true,
                "--exact" => asked.exact = true,
                "--skip" => asked.skip.extend(args.next()),
                // Flags that take a value: the value is no filter.
                "--format" | "--test-threads" | "--color" | "--logfile" | "-Z" => {
                    args.next();
                }
                _ if arg.starts_with('-') => {}
                _ => asked.filters.push(arg),
            }
        }
        asked
    }

    fn wants(&self, name: &str) -> bool {
        let matches = |pattern: &String| {
            if self.exact {
                name == pattern
            } else {
                name.contains(pattern.as_str())
            }
        };
        !self.ignored
            && (self.filters.is_empty() || self.filters.iter().any(matches))
            && !self.skip.iter().any(matches)
    }
}

fn main() -> ExitCode {
    let asked = Asked::from_args(std::env::args().skip(1));
    let wanted = KINDS.into_iter().filter(|(name, _)| asked.wants(name));
    if asked.list {
        for (name, _) in wanted {
            println!("{name}: test");
        }
        return ExitCode::SUCCESS;
    }
    if ljos_runtime::set_alloc_counter(&ALLOC).is_err() {
        unreachable!("the counter is given once");
    }
    let mut failed = false;
    for (name, check) in wanted {
        match check() {
            Ok(()) => println!("test {name} ... ok"),
            Err(why) => {
                println!("test {name} ... FAILED\n  the runtime's own work, {name}: {why}");
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
