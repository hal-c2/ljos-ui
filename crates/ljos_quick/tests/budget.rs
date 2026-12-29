// Kept out of tests/it: its #[global_allocator] would be every module's allocator.
//! What a new instance costs, counted exactly: graph nodes by kind, engine
//! objects, lookups by name, heap allocations and the bytes they keep.
//! The delegate track
//! (docs/adr/0001, 0002) lowers these numbers step by step; each step
//! updates the pin it lowers, so a step that raises one fails here first.
//!
//! The counts are per thread (the allocator's and the lookups'), and every
//! case warms the process-wide caches before it counts, so the numbers do
//! not depend on which test ran first. The cases run one at a time: one
//! filling a process-wide cache while another counts moved the other's
//! census under load (B26: a binding or value more, now and then).

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::rc::Rc;

use common::*;
use ljos_engine::{Engine, Lookups, ObjectId, Value, lookups};
use ljos_quick::{Item, QuickScene, child_items, reduced_motion};
use ljos_reactive::Census;
use ljos_runtime::{Time, VirtualClock};

thread_local! {
    // The clock of the engine made last, which the frames are for.
    static CLOCK: std::cell::RefCell<Rc<VirtualClock>> = Default::default();
}

/// An engine on a clock only the frames move. On the machine's clock each
/// frame's incubation budget is spent in its time, so how many rows a
/// frame makes, and what they cost, would follow how busy the machine is.
fn engine() -> Engine {
    let e = common::engine();
    let clock = Rc::new(VirtualClock::new());
    CLOCK.with(|c| *c.borrow_mut() = Rc::clone(&clock));
    e.set_clock(clock);
    e
}

fn frame_at(s: &mut QuickScene, e: &Engine, ms: u64) {
    let t = Time::from_millis(ms);
    CLOCK.with(|c| c.borrow().set(t));
    s.frame(e, t);
}

struct Counting;

thread_local! {
    // A const initialiser and no destructor: the allocator may run while
    // the thread's locals are being torn down.
    static ALLOCS: Cell<u64> = const { Cell::new(0) };
    // Bytes allocated and not yet freed: what an instance keeps, where
    // the count of calls cannot tell a small box from a large one.
    static LIVE: Cell<i64> = const { Cell::new(0) };
    // Bytes asked for, freed since or not: a list copied and dropped is one
    // call and keeps nothing, and only this grows with its length.
    static ASKED: Cell<i64> = const { Cell::new(0) };
}

fn bump(bytes: i64) {
    let _ = ALLOCS.try_with(|c| c.set(c.get() + 1));
    let _ = ASKED.try_with(|c| c.set(c.get() + bytes.max(0)));
    keep(bytes);
}

fn keep(bytes: i64) {
    let _ = LIVE.try_with(|c| c.set(c.get() + bytes));
}

// SAFETY: every call forwards to `System` unchanged; the count is a side
// effect that neither allocates nor touches the memory.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        bump(l.size() as i64);
        // SAFETY: the caller's contract, passed on.
        unsafe { System.alloc(l) }
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        bump(l.size() as i64);
        // SAFETY: the caller's contract, passed on.
        unsafe { System.alloc_zeroed(l) }
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        bump(size as i64 - l.size() as i64);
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

static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Held for the whole case; a case that failed leaves it poisoned, which
/// says nothing about the next one.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner())
}

/// The counts a test pins: what a step added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Budget {
    objects: usize,
    graph: Census,
    lookups: Lookups,
    allocations: u64,
    /// Heap bytes the step left allocated. A list that grew counts its
    /// whole new capacity on the step that grew it.
    bytes: i64,
}

fn now(e: &Engine) -> Budget {
    Budget {
        objects: e.object_count(),
        graph: e.graph().census(),
        lookups: lookups(),
        allocations: ALLOCS.with(Cell::get),
        bytes: LIVE.with(Cell::get),
    }
}

/// What `step` and the frames after it added.
fn spent(e: &Engine, s: &mut QuickScene, from: u64, step: impl FnOnce()) -> Budget {
    let a = now(e);
    step();
    for i in 0..FRAMES {
        frame_at(s, e, from + i * 16);
    }
    between(a, now(e))
}

/// What happened between `a` and `b`.
fn between(a: Budget, b: Budget) -> Budget {
    Budget {
        objects: b.objects - a.objects,
        graph: Census {
            values: b.graph.values - a.graph.values,
            bindings: b.graph.bindings - a.graph.bindings,
            effects: b.graph.effects - a.graph.effects,
            scopes: b.graph.scopes - a.graph.scopes,
        },
        lookups: b.lookups - a.lookups,
        allocations: b.allocations - a.allocations,
        bytes: b.bytes - a.bytes,
    }
}

// Enough for a new row to be laid out, polished and drawn; an idle frame
// after that adds nothing, so more frames give the same counts.
const FRAMES: u64 = 4;

fn settle(s: &mut QuickScene, e: &Engine, from: u64) {
    // With motion reduced a view would skip what it animates, and the
    // counts would be lower than an application pays.
    assert!(!reduced_motion(e), "counted with reduced motion");
    for i in 0..40 {
        frame_at(s, e, from + i * 16);
    }
}

fn shown(e: &Engine, view: ObjectId) -> usize {
    let content = get(e, view, "contentItem").as_object().unwrap();
    child_items(e, content).len()
}

/// The ListView delegate of `bench/listview.qml`: a Rectangle with a
/// required index, a binding to the view's width and a Text anchored in it.
/// A row's text: one short line.
const ONE_LINE: &str = r##"Text {
        anchors.verticalCenter: parent.verticalCenter
        x: 12
        text: "Row " + row.index
      }"##;

/// A row's text: a message wrapped on two lines, the second elided.
const WRAPPED: &str = r##"Text {
        x: 12
        width: row.width - 24
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
        text: "Message " + row.index + ": the quick brown fox jumps over the lazy dog while light falls on northern hills and every small window glows"
      }"##;

fn listview_delegates(text: &str) -> (Budget, usize) {
    listview_delegates_to(text, 1000.0)
}

/// What growing the window to `height` made: the view's new rows.
fn listview_delegates_to(text: &str, height: f64) -> (Budget, usize) {
    let e = engine();
    let root = load(
        &e,
        &format!(
            r##"import QtQuick
Rectangle {{
  width: 400; height: 200
  ListView {{
    objectName: "view"
    anchors.fill: parent
    cacheBuffer: 0
    model: 10000
    delegate: Rectangle {{
      id: row
      required property int index
      width: ListView.view.width
      height: 40
      color: index % 2 ? "#eeeeee" : "white"
      {text}
    }}
  }}
}}
"##
        ),
    );
    let view = find(&e, root, "view");
    let mut s = scene(&e, root, 400.0, 1000.0);
    settle(&mut s, &e, 0);
    // Warm: the first rows link what every later one shares.
    set(&e, root, "height", Value::from(600.0));
    settle(&mut s, &e, 1000);
    let before = shown(&e, view);
    // By index: the step looks nothing up itself, so what is counted is
    // what the new delegates cost.
    let b = spent(&e, &mut s, 2000, || {
        e.set(root, Item::HEIGHT, height).unwrap();
    });
    (b, shown(&e, view) - before)
}

/// An Item holding a Text, made by `Component.createObject` ten at a time.
fn plain_items() -> (Budget, usize) {
    plain_items_times(1)
}

fn plain_items_times(times: usize) -> (Budget, usize) {
    let (e, mut s, root, _) = plain_scene();
    let before = e.children(root).len();
    let make = e.method_index(root, "make").unwrap();
    let b = spent(&e, &mut s, 2000, || {
        for _ in 0..times {
            e.invoke(root, make, &[]).unwrap();
        }
    });
    (b, e.children(root).len() - before)
}

/// The scene of [`plain_items`], warmed by a first ten, which are given.
fn plain_scene() -> (Engine, QuickScene, ObjectId, Vec<ObjectId>) {
    let e = engine();
    let root = load(
        &e,
        r##"import QtQuick
Item {
  width: 400; height: 600
  function make() {
    for (var i = 0; i < 10; i++) one.createObject(this, { y: 20 * i })
  }
  Component {
    id: one
    Item {
      id: item
      width: 100; height: 20
      Text { text: "Row"; width: item.width }
    }
  }
}
"##,
    );
    let mut s = scene(&e, root, 400.0, 600.0);
    settle(&mut s, &e, 0);
    // Warm: the first instance links what every later one shares.
    let before = e.children(root);
    e.invoke_by_name(root, "make", &[]).unwrap();
    settle(&mut s, &e, 1000);
    let made = made_since(&e, root, &before);
    (e, s, root, made)
}

fn made_since(e: &Engine, root: ObjectId, before: &[ObjectId]) -> Vec<ObjectId> {
    let mut made = e.children(root);
    made.retain(|c| !before.contains(c));
    made
}

/// What ten instances of [`plain_items`] gave back when destroyed, and
/// what destroying them allocated.
#[derive(Debug, PartialEq, Eq)]
struct Teardown {
    objects: usize,
    scopes: usize,
    nodes: usize,
    allocations: u64,
    /// Heap bytes destroying them gave back.
    freed: i64,
}

fn plain_teardown() -> Teardown {
    let (e, mut s, root, warm) = plain_scene();
    // The first ten destroyed warm what teardown keeps for the next.
    for c in warm.iter().rev() {
        e.destroy_now(*c);
    }
    settle(&mut s, &e, 2000);
    let before = e.children(root);
    e.invoke_by_name(root, "make", &[]).unwrap();
    settle(&mut s, &e, 3000);
    let made = made_since(&e, root, &before);
    assert_eq!(made.len(), 10);
    let a = now(&e);
    for c in made.iter().rev() {
        e.destroy_now(*c);
    }
    for i in 0..FRAMES {
        frame_at(&mut s, &e, 4000 + i * 16);
    }
    let b = now(&e);
    let nodes = |c: Census| c.values + c.bindings + c.effects;
    Teardown {
        objects: a.objects - b.objects,
        scopes: a.graph.scopes - b.graph.scopes,
        nodes: nodes(a.graph) - nodes(b.graph),
        allocations: b.allocations - a.allocations,
        freed: a.bytes - b.bytes,
    }
}

#[test]
fn ten_listview_delegates() {
    let _alone = alone();
    let (b, made) = listview_delegates(ONE_LINE);
    assert_eq!(made, 10);
    // Per delegate: 3 objects (the Rectangle, the Text and what they hold
    // attached or grouped), 4 values, 6 bindings, 3 effects, 2 scopes,
    // no member or type lookups, 120.9 allocations. What the component
    // writes and binds goes by index once its plan is linked, and its id
    // (`row`) is found by slot without being written down. The row plan
    // writes `index` on the delegate itself: no row object, and no
    // binding to one.
    // Of the text's, a run's glyphs are read from Parley once and reserved
    // for, not grown as they come (two fewer), and its lines' items are
    // kept between measuring and painting (one more).
    // A one-line plain text is shaped without Parley's builder and the
    // layout it makes (fifteen fewer). A binding is one allocation, the
    // creator's closure inside the graph's box with the wrapper (seven
    // fewer, B26), and a scope's node list is made the size the
    // declaration's last one was.
    // A new row's run is kept for when the row is shown again, its text
    // and its glyphs (21 more), and a row analyses as one before it did,
    // without Parley's analyser (seven fewer).
    // The scene keeps one record an item, its effects held inline, where it
    // kept a map per concern, a list of effects and a box for the inherited
    // layers (twenty-five fewer, B27);
    // only the Text is anchored, and only an anchored item has an anchors
    // effect (the Rectangle's, and nineteen fewer). An item's place and
    // geometry are marks its properties' change hooks set, read at the
    // frame, where each was an effect (four effects and ten allocations
    // fewer a delegate, B28).
    // A text is shaped by harfrust as Parley drives it once its font is set
    // up, which sets up the font's lookups as texts first use them (17
    // more here, the rows' digits being new; none once they are, TEXT5).
    // What an item inherits, `visible` and `enabled`, is passed down by
    // its parent's change hooks, where each item had an effect that read
    // its parent's: an effect, a value and two allocations fewer a
    // delegate (B29). A text's inputs are shared between its marks and its
    // paint, one box where both held a copy (one more a delegate), and the
    // side maps of what marks carry grew (four more). The scene's list of
    // what moved, reused between frames, makes one fewer (MIR). 26.6 kB
    // kept a delegate: the step that grew those maps pays for their room
    // ([`bytes_a_thousand_instances_keep`]).
    // What an item shows of its children is matched to them when their
    // list's change hook, a Loader's, the end of an incubation or a
    // destruction marks it, where each item had an effect reading them:
    // two effects and 5.6 allocations fewer a delegate (B30). An item's
    // `parent` and `focus` are acted on by their change hooks, where each
    // item had an effect watching each, which made it a value too: four
    // effects, four values and 5.1 allocations fewer a delegate (B30).
    // Anchors hold from an item's completion, as Qt's do, not from the
    // first frame: an item completed before its parent waits for it in a
    // table the delegates share (96 bytes, no allocation more).
    // `Qt.inputMethod` is one object an engine, made when JavaScript starts:
    // nothing a delegate pays, but the object table's next growth now falls
    // inside the count (one allocation, 3.6 kB, once).
    // A font holds what few fonts set, its families after the first,
    // `features` and `variableAxes`, behind one pointer: 24 bytes fewer a
    // font, and a delegate's text holds one. A text's style has room for
    // that list, one pointer: 16 bytes a delegate's text. A row's way back
    // from a resource fault (its backoff, boxed at the first fault) is one
    // pointer a row: 128 bytes here, the row list's room for 16.
    // A Rectangle's `border.dash` and `border.dashOffset` are 48 bytes a
    // delegate's rectangle, kept in its border group. A border that is not
    // dashed reads only whether `border.dash` was given, which its paint
    // follows so that a pattern given later is drawn: a value and about an
    // allocation a delegate. The graph's pages then grow at another count,
    // which keeps 3.7 kB less here.
    // A text's inputs keep the lines a `lineLaidOut` handler laid out: 8
    // bytes, in both copies a text keeps of its inputs (16 bytes a text).
    // `Text.fontInfo` is 16 bytes a text. The room `fontSizeMode` fits a text
    // to is boxed, as few texts have it: 32 bytes less in each copy.
    // An object keeps the nodes its properties have, not a place for one
    // for every property (#1585): 25 kB less here, and with a written-over
    // property's first layer in one allocation, 20 fewer.
    assert_eq!(
        b,
        Budget {
            objects: 30,
            graph: Census {
                values: 50,
                bindings: 60,
                effects: 30,
                scopes: 20,
            },
            lookups: Lookups {
                members: 0,
                types: 0,
                names: 0,
                atoms: 0,
            },
            allocations: 1198,
            bytes: 126536,
        }
    );
}

#[test]
fn ten_wrapped_listview_delegates() {
    let _alone = alone();
    let (b, made) = listview_delegates(WRAPPED);
    assert_eq!(made, 10);
    // Per delegate: 3 objects, 2 values, 5 bindings, 2 effects, 2
    // scopes; 123.2 allocations. The two enumerations its text names,
    // `Text.WordWrap` and `Text.ElideRight`, are looked up as a type once
    // for the file, not once a delegate (twenty fewer lookups, TEXT5).
    // The text is broken into lines and its last line elided without
    // Parley's builder or the layouts it makes (32 fewer a delegate,
    // TEXT4).
    // The scene's one record an item, and an anchors effect only for an
    // anchored item, make 82 fewer and 20 fewer effects (B27). Place and
    // geometry as marks a change hook sets make 4 fewer effects a
    // delegate (B28).
    // Its text is shaped by harfrust as Parley drives it once the font is
    // set up, which sets the font's lookups up as texts first use them (56
    // more here, in the first rows; a fifth of an allocation a text once a
    // scroll has warmed the font, TEXT5).
    // What it inherits passed down by its parent's change hooks, where it
    // had an effect, makes 30 fewer, 20 fewer values and 20 fewer effects
    // (B29), and a text's inputs in one box its marks and paint share, 14
    // more. Its structure marked by change hooks, where each item had an
    // effect, makes 20 fewer effects and 57 fewer allocations (B30), and
    // `parent` and `focus` acted on by change hooks, not watched, 40 fewer
    // effects, 40 fewer values and 49 fewer allocations. The graph's nodes
    // in pages of 1024 that stay where they are, not in one vector that
    // doubles, make one fewer and keep 53 kB less, the doubling's spare
    // room (MEM3). The scene's list of what moved, reused, one fewer (MIR).
    // A row's way back from a resource fault (its backoff, boxed at the
    // first fault) is one pointer a row: 128 bytes here, the row list's
    // room for 16. A rectangle's `border.dash` and `border.dashOffset`
    // are 48 bytes more, and whether `border.dash` was given, which its
    // paint follows, a value and two allocations a delegate.
    // 23.2 kB kept a delegate.
    // A text's inputs keep the lines a `lineLaidOut` handler laid out: 8
    // bytes, in both copies a text keeps of its inputs (16 bytes a text).
    // `Text.fontInfo` is 16 bytes a text. The room `fontSizeMode` fits a text
    // to is boxed, as few texts have it: 32 bytes less in each copy.
    // An object keeps the nodes its properties have, not a place for one
    // for every property (#1585): 23.5 kB less here.
    assert_eq!(
        b,
        Budget {
            objects: 30,
            graph: Census {
                values: 30,
                bindings: 50,
                effects: 20,
                scopes: 20,
            },
            lookups: Lookups {
                members: 0,
                types: 0,
                names: 0,
                atoms: 0,
            },
            allocations: 1251,
            bytes: 184769,
        }
    );
}

#[test]
fn ten_plain_items() {
    let _alone = alone();
    let (b, made) = plain_items();
    assert_eq!(made, 10);
    // Per instance: 2 objects, no values, 2 bindings, 1 effect, 2 scopes,
    // 1 member lookup (the property `createObject` is given, by its name)
    // and no type lookups, 67.4 allocations; the id (`item`) is found
    // by slot. One of the ten grows what keeps a text's lines' items
    // between measuring and painting. A one-line plain text is laid out
    // without Parley's builder (fifteen fewer over the ten), and B26 put
    // each binding in one box (thirty fewer). B27's one scene record an
    // item took twenty-eight off, and an anchors effect only for an item
    // with an anchor, which neither has, forty-nine more. B28's marks for
    // an item's place and geometry, where it had an effect each, took
    // seventy-three more. B29 passes down what an item inherits from its
    // parent's change hooks, where each item had an effect reading it:
    // twenty effects, twenty values and forty-seven allocations fewer,
    // and shares a text's inputs between its marks and its paint in one
    // box, thirteen more. A call keeps which of its arguments are data in
    // bits, not a list (ten fewer, B12b). B30 marks an item's structure
    // from change hooks and the end of an incubation or a destruction,
    // where each item had an effect: twenty effects and fifty-five
    // allocations fewer, and acts on `parent` and `focus` from their
    // change hooks, where each item watched both: forty effects, forty
    // values and sixty allocations fewer. The graph's nodes in pages, not
    // a vector that doubles, two fewer and 14 kB less (MEM3). The scene's
    // list of what moved, reused, one fewer (MIR). 11.2 kB kept an instance.
    // `fetch`'s helper is one more object an engine, made when JavaScript
    // starts, as `Qt.inputMethod`'s is: nothing an item pays, but the
    // object table's growth falls elsewhere in the count (192 bytes).
    // What frees the script values Rust let go of keeps its lists between
    // runs, which nested runs now do too (#591): six fewer.
    // A context knows the file it is made for, so an id a Bound inline
    // component reads is looked for no further out: 8 bytes a context
    // (128 bytes).
    // A text's inputs keep the lines a `lineLaidOut` handler laid out: 8
    // bytes, in both copies a text keeps of its inputs (16 bytes a text).
    // `Text.fontInfo` is 16 bytes a text. The room `fontSizeMode` fits a text
    // to is boxed, as few texts have it: 32 bytes less in each copy.
    // An object keeps the nodes its properties have, not a place for one
    // for every property (#1585): 12.6 kB less here.
    assert_eq!(
        b,
        Budget {
            objects: 20,
            graph: Census {
                values: 0,
                bindings: 20,
                effects: 10,
                scopes: 20,
            },
            lookups: Lookups {
                members: 10,
                types: 0,
                names: 0,
                atoms: 0,
            },
            allocations: 665,
            bytes: 107272,
        }
    );
}

#[test]
fn ten_plain_items_torn_down() {
    let _alone = alone();
    // Every object, scope and node the ten made goes, each scope's nodes
    // together; the scopes' node lists and the disposal's are kept for
    // the next ones. 5.7 allocations an instance: the scene forgetting
    // its items, the header list and a list edit of the holder. B26 took
    // it from 13.7 by holding the walks over the dead inline. Two nodes
    // fewer an instance since B27: neither item is anchored, and has no
    // anchors effect to let go of; four fewer since B28, which keeps an
    // item's place and geometry as marks and not as two effects an item,
    // four fewer since B29, which has no inherit effect an item, and four
    // fewer since B30, which has no structure effect an item, and eight
    // fewer for the `parent` and `focus` it no longer watches. Three
    // allocations fewer since the scene sweeps the dead its destroy hook
    // lists, not a list it gathered by walking all its items. 5.5 kB
    // given back an instance; the rest of what one kept is room the next
    // ones use.
    // A text's inputs keep the lines a `lineLaidOut` handler laid out: 8
    // bytes, in both copies a text keeps of its inputs (16 bytes a text).
    // `Text.fontInfo` is 16 bytes a text. The room `fontSizeMode` fits a text
    // to is boxed, as few texts have it: 32 bytes less in each copy.
    assert_eq!(
        plain_teardown(),
        Teardown {
            objects: 20,
            scopes: 20,
            nodes: 30,
            allocations: 53,
            freed: 54414,
        }
    );
}

/// Heap bytes an instance keeps, over a thousand: the pins of ten see
/// the step in which a list or a map grew, where a thousand spread it as
/// an application that makes many pays it.
#[derive(Debug, PartialEq, Eq)]
struct Kept {
    one_line: i64,
    wrapped: i64,
    plain: i64,
}

#[test]
fn bytes_a_thousand_instances_keep() {
    let _alone = alone();
    let each = |(b, made): (Budget, usize)| {
        assert_eq!(made, 1000);
        b.bytes / made as i64
    };
    // A row is 40 high, and the window was 600.
    let kept = Kept {
        one_line: each(listview_delegates_to(ONE_LINE, 40600.0)),
        wrapped: each(listview_delegates_to(WRAPPED, 40600.0)),
        plain: each(plain_items_times(100)),
    };
    // B29 holds what is large and rare apart from the marks and record
    // every item has (688 and 576 bytes, now 56 and 328): 27.3, 29.3
    // and 17.1 kB before; B12b's call path keeps eight or nine more.
    // B30 drops the structure effect of each item (26.0, 28.9 and 15.9 kB
    // before), and the watches of `parent` and `focus` with the values
    // they made (25.9, 25.1 and 15.8 kB before). The graph's nodes in
    // pages, not a vector that doubles, leave out its spare room (22.0,
    // 25.0 and 11.7 kB before, MEM3). MIR's smaller record, 264 bytes
    // where it was 328, leaves 0.1 kB less each (21.1, 23.3 and 11.3 kB
    // before). An item without the accessible record nothing read keeps
    // 48 bytes less (20.9, 23.2 and 11.2 kB before). Anchors held from
    // completion, not from the first frame, leave the anchored rows 90
    // bytes less each (20.9 kB before). `Text.renderTypeQuality` is 16 bytes
    // a text, and a render node's count of children below it held in 32
    // bits gives them back. `Qt.inputMethod`'s one object moves when the
    // object table grows, which is the 12 bytes `plain` shows. A font's
    // families after the first, `features` and `variableAxes` behind one
    // pointer leave 24 bytes less each (20.8, 23.1 and 11.1 kB before),
    // and a text style's pointer to its list of families gives back 16
    // bytes for each copy of the style an instance keeps (48 one-line,
    // 16 wrapped and plain). A node's count of the change that marked it,
    // 64 bits where a byte wrapped, is 8 bytes a node (20.8, 23.1 and
    // 11.1 kB before). `fetch`'s helper, one more object an engine, moves
    // that growth again: 12 bytes more `plain` (11.1 kB before). A
    // context's file, which an id a Bound inline component reads stops at,
    // is 8 bytes an instance. A delegate row's way back from a resource
    // fault, boxed at the first, is 8 bytes more one-line and wrapped
    // (20.9 and 23.2 kB before). A Rectangle's `border.dash` and
    // `border.dashOffset` are 48 bytes a rectangle, one-line and wrapped,
    // and the value its paint follows to see `border.dash` given; the
    // graph's pages fill at another count, 0.2 kB more one-line (20.9 and
    // 23.2 kB before). The rest
    // is mostly the graph's nodes, the objects and the text's runs.
    // A text's inputs keep the lines a `lineLaidOut` handler laid out: 8
    // bytes, in both copies a text keeps of its inputs (16 bytes a text).
    // `Text.fontInfo` is 16 bytes a text. The room `fontSizeMode` fits a text
    // to is boxed, as few texts have it: 32 bytes less in each copy.
    // An object keeps the nodes its properties have, where it kept a place
    // for one for every property, 8 bytes each (21.2, 23.3 and 11.2 kB
    // before, #1585). An item's own anchor lines hold the item alone, 28
    // bytes less an item, and `visibleChildren` is 8 of them (#1662).
    // The reason an item has focus is a byte, not a word, which pays for
    // its `containmentMask` (#1729).
    assert_eq!(
        kept,
        Kept {
            one_line: 18527,
            wrapped: 20767,
            plain: 9783,
        }
    );
}

/// A hundred rows a script gives a ListModel no view shows, each an object
/// literal of one number: what `append` costs beyond the script's own loop.
fn hundred_appends() -> Budget {
    let e = engine();
    let root = load(
        &e,
        r##"import QtQuick
Item {
  width: 100; height: 100
  ListModel { id: m }
  function fill() { for (var i = 0; i < 100; i++) m.append({ n: i }) }
}
"##,
    );
    let mut s = scene(&e, root, 100.0, 100.0);
    settle(&mut s, &e, 0);
    // Warm: the first rows make the role and what every later row shares.
    let fill = e.method_index(root, "fill").unwrap();
    e.invoke(root, fill, &[]).unwrap();
    settle(&mut s, &e, 1000);
    spent(&e, &mut s, 2000, || {
        e.invoke(root, fill, &[]).unwrap();
    })
}

#[test]
fn hundred_list_model_appends() {
    let _alone = alone();
    // Per row: no lookup, and 7.02 allocations. A model nobody connected
    // to sends no row signals without finding them by name (two member
    // lookups fewer, B12), and one row is held without a list of its own
    // on its way in (two fewer). Of the seven, the row's own are its
    // entries, its role's name and its values; the rest is the call's
    // (the script's object kept for it, its arguments) and the rows' list
    // growing. B12b's call path, which takes the arguments it is given
    // and not copies, took twelve off over the hundred.
    assert_eq!(
        hundred_appends(),
        Budget {
            objects: 0,
            graph: Census {
                values: 0,
                bindings: 0,
                effects: 0,
                scopes: 0,
            },
            lookups: Lookups {
                members: 0,
                types: 0,
                names: 0,
                atoms: 0,
            },
            allocations: 702,
            bytes: 7744,
        }
    );
}

/// A second instance of a `Row` of `n` items with sizes, under `import`,
/// laid out: what it added. The first instance warms what they share.
fn row_of(import: &str, n: usize) -> Budget {
    let e = engine();
    // Ljós's API is written in a `.ljos` file; the extension says which.
    let main = if import.starts_with("Ljos.") {
        "Main.ljos"
    } else {
        "Main"
    };
    let children: String = (0..n)
        .map(|i| format!("    Item {{ width: {}; height: 10 }}\n", 10 + i))
        .collect();
    let source = format!(
        "import {import}\nItem {{\n  width: 2000; height: 100\n  Row {{\n    objectName: \"row\"\n    \
         spacing: 2\n{children}  }}\n}}\n"
    );
    compile(&e, &[(main, &source)]);
    let make = |from: u64| {
        let root = e
            .create_from_url("Main", None, Vec::new())
            .unwrap_or_else(|err| panic!("{import}: {err}"));
        let mut s = scene(&e, root, 2000.0, 100.0);
        settle(&mut s, &e, from);
        (root, s)
    };
    let _warm = make(0);
    let a = now(&e);
    let (root, s) = make(1000);
    let b = now(&e);
    // Laid out: the last is after every other and its spacing.
    let row = find(&e, root, "row");
    let last = *child_items(&e, row).last().unwrap();
    let x = (0..n - 1).map(|i| 10 + i + 2).sum::<usize>();
    assert_eq!(num(&e, last, "x"), x as f64, "{import}");
    drop(s);
    between(a, b)
}

/// `Ljos.Layout`'s `Row` of children that only have sizes is a positioner, at
/// a positioner's cost (docs/DIALECT.md): no more objects, nodes,
/// allocations or bytes than QtQuick's `Row` of the same children, in all
/// and for each child more.
#[test]
fn a_box_of_fixed_children_costs_no_more_than_a_row_positioner() {
    let _alone = alone();
    let qt = [row_of("QtQuick", 10), row_of("QtQuick", 20)];
    const LJOS: &str = "Ljos.Ui\nimport Ljos.Layout";
    let ljos = [row_of(LJOS, 10), row_of(LJOS, 20)];
    let nodes = |b: &Budget| b.graph.values + b.graph.bindings + b.graph.effects + b.graph.scopes;
    let said = format!("QtQuick {qt:#?}\nLjos.Layout {ljos:#?}");
    for i in 0..2 {
        assert!(ljos[i].objects <= qt[i].objects, "{said}");
        assert!(nodes(&ljos[i]) <= nodes(&qt[i]), "{said}");
        assert!(ljos[i].allocations <= qt[i].allocations, "{said}");
        assert!(ljos[i].bytes <= qt[i].bytes, "{said}");
    }
    let more = |b: &[Budget; 2]| (b[1].allocations - b[0].allocations, b[1].bytes - b[0].bytes);
    let (ljos_more, qt_more) = (more(&ljos), more(&qt));
    assert!(ljos_more.0 <= qt_more.0, "{said}");
    assert!(ljos_more.1 <= qt_more.1, "{said}");
}

/// A hundred cells of a sprite sheet drawn from a script on a Canvas: a
/// colour, `globalAlpha` and a one-pixel `fillRect` each. What the calls
/// into the context cost, without the frames that put the pixels on screen.
fn hundred_canvas_cells() -> Budget {
    let e = engine();
    // Script has a clock of its own, the machine's: a call over its soft
    // limit is named for a warning, and the name is allocated. Set here and
    // not in `engine`, since it starts the JS host, which other cases never do.
    let long = std::time::Duration::from_secs(600);
    e.set_js_dispatch_budget(long, long).unwrap();
    let root = load(
        &e,
        r##"import QtQuick
Canvas {
  width: 20; height: 20
  property var ctx: null
  function cells() {
    if (ctx === null) ctx = getContext("2d")
    for (var p = 0; p < 100; p++) {
      ctx.fillStyle = p % 2 ? "#e0a070" : "#30406a"
      ctx.globalAlpha = 1
      ctx.fillRect(p % 10, p / 10 | 0, 1, 1)
    }
  }
}
"##,
    );
    let mut s = scene(&e, root, 20.0, 20.0);
    settle(&mut s, &e, 0);
    // Warm: the first round makes the context and what every later call
    // shares.
    let cells = e.method_index(root, "cells").unwrap();
    e.invoke(root, cells, &[]).unwrap();
    settle(&mut s, &e, 1000);
    let a = now(&e);
    e.invoke(root, cells, &[]).unwrap();
    between(a, now(&e))
}

// Every 2D-context call crosses from script to native. Each of the
// hundred cells sets a style, an alpha and fills one pixel; the count
// pins what that crossing allocates (2337 before #633 sent the
// arguments of short calls one by one rather than as an array).
#[test]
fn hundred_canvas_cells_drawn_from_script() {
    let _alone = alone();
    let got = hundred_canvas_cells();
    // The bytes are what the painter keeps of the cells it was given
    // (18747 before #633 and after it), and the painter's buffers follow
    // the machine: CI keeps 64 more. They are bounded, not pinned.
    // Whole-pixel cells inside the canvas are rectangle fills, with no
    // path outline to build (#608): 1537 allocations before.
    assert!(got.bytes <= 20_000, "{got:?}");
    assert_eq!(
        got,
        Budget {
            objects: 0,
            graph: Census {
                values: 0,
                bindings: 0,
                effects: 0,
                scopes: 0,
            },
            lookups: Lookups {
                members: 0,
                types: 0,
                names: 0,
                atoms: 0,
            },
            allocations: 1334,
            bytes: got.bytes,
        }
    );
}

/// Ways to give a parent `n` children and to take them out again, each an
/// item with `grow(n)` and `shrink()`.
const PARENTS: &[(&str, &str)] = &[
    (
        "Repeater",
        "property int rows: 0
  function grow(n) { rows = n }
  function shrink() { rows = 0 }
  Column { Repeater { model: root.rows; Item { height: 1 } } }",
    ),
    (
        "Repeater among siblings, appended to",
        "function grow(n) { for (var i = 0; i < n; i++) m.append({ n: i }) }
  function shrink() { while (m.count > 0) m.remove(m.count - 1) }
  ListModel { id: m }
  Item { Item {} Repeater { model: m; Item {} } Timer {} Item {} }",
    ),
    (
        // Not at the front, where each row that arrives gives every later
        // one another index.
        "Repeater, rows put before the last",
        "function grow(n) { for (var i = 0; i < n; i++) m.insert(Math.max(0, m.count - 1), { n: i }) }
  function shrink() { while (m.count > 0) m.remove(Math.max(0, m.count - 2)) }
  ListModel { id: m }
  Item { Repeater { model: m; Item {} } }",
    ),
    (
        "Repeater of Loaders",
        "property int rows: 0
  function grow(n) { rows = n }
  function shrink() { rows = 0 }
  Component { id: one; Item {} }
  Item { Repeater { model: root.rows; Loader { sourceComponent: one } } }",
    ),
    (
        "ListView",
        "property int rows: 0
  function grow(n) { rows = n }
  function shrink() { rows = 0 }
  ListView { width: 10; height: 1e6; model: root.rows; delegate: Item { width: 10; height: 1 } }",
    ),
    (
        "ListView, rows that go one by one",
        "function grow(n) { while (m.count < n) m.append({ n: 0 }) }
  function shrink() { while (m.count > 0) m.remove(m.count - 1) }
  ListModel { id: m }
  ListView { width: 10; height: 1e6; model: m; delegate: Item { width: 10; height: 1 } }",
    ),
    (
        "GridView",
        "property int rows: 0
  function grow(n) { rows = n }
  function shrink() { rows = 0 }
  GridView {
    width: 10; height: 1e6; cellWidth: 5; cellHeight: 1
    model: root.rows; delegate: Item { width: 5; height: 1 }
  }",
    ),
    (
        "Instantiator",
        "property int rows: 0
  function grow(n) { rows = n }
  function shrink() { rows = 0 }
  Item {
    id: box
    Instantiator {
      model: root.rows
      Item {}
      onObjectAdded: (i, o) => { o.parent = box }
      onObjectRemoved: (i, o) => { o.parent = null }
    }
  }",
    ),
    (
        "createObject",
        "property var made: []
  function grow(n) { for (var i = 0; i < n; i++) made.push(one.createObject(box)) }
  function shrink() { while (made.length > 0) made.pop().destroy() }
  Component { id: one; Item {} }
  Item { id: box }",
    ),
    (
        "children and data, by script",
        "property var made: []
  function grow(n) {
    for (var i = 0; i < n; i++) {
      var o = one.createObject(null)
      made.push(o)
      if (i % 2) box.children.push(o); else box.data.push(o)
    }
  }
  function shrink() { while (made.length > 0) made.pop().parent = null }
  Component { id: one; Item {} }
  Item { id: box }",
    ),
];

/// The bytes asked for to give a parent `n` children, and to take them
/// out, by the child.
fn asked_per_child(body: &str, n: i32) -> (i64, i64) {
    let e = engine();
    let root = load(
        &e,
        &format!("import QtQuick\nimport QtQml\nItem {{\n  id: root\n  {body}\n}}\n"),
    );
    let mut s = scene(&e, root, 100.0, 100.0);
    settle(&mut s, &e, 0);
    // What is counted is bytes, so a script may take the time it takes: on a
    // busy machine a debug build's limit would stop it halfway, and the
    // counts would be those of a part.
    let long = std::time::Duration::from_secs(600);
    e.set_js_dispatch_budget(long, long).unwrap();
    let mut from = 1000;
    let mut asked = |name: &str, args: &[Value]| {
        let a = ASKED.with(Cell::get);
        let (done, faults) = e.noting_faults(|| e.invoke_by_name(root, name, args));
        done.unwrap();
        assert!(faults.is_empty(), "{name} of {body}: {faults:?}");
        settle(&mut s, &e, from);
        from += 1000;
        (ASKED.with(Cell::get) - a) / i64::from(n)
    };
    // Warm: the first child links what every later one shares.
    asked("grow", &[Value::Int(3)]);
    asked("shrink", &[]);
    let objects = e.object_count();
    let grow = asked("grow", &[Value::Int(n)]);
    assert!(e.object_count() >= objects + n as usize, "{body}");
    let shrink = asked("shrink", &[]);
    (grow, shrink)
}

/// The bytes asked for to make an item with `n` children declared in it,
/// by the child.
fn asked_per_declared(n: usize) -> i64 {
    let e = engine();
    compile(
        &e,
        &[(
            "Main",
            &format!("import QtQuick\nItem {{\n{}}}\n", "  Item {}\n".repeat(n)),
        )],
    );
    let _warm = e.create_from_url("Main", None, Vec::new()).unwrap();
    let a = ASKED.with(Cell::get);
    let root = e.create_from_url("Main", None, Vec::new()).unwrap();
    assert_eq!(child_items(&e, root).len(), n);
    (ASKED.with(Cell::get) - a) / n as i64
}

/// A child costs what it costs however many its parent has: nothing that
/// adds one or takes one out copies the parent's `children` or `data`.
/// Ten times the children, each may ask for a little more (the engine's
/// tables grow in steps, so a step may fall on either side), but not for a
/// list of them: 2,000 entries are 32,000 bytes.
#[test]
fn a_child_costs_the_same_however_many_its_parent_has() {
    let _alone = alone();
    let mut wrong = Vec::new();
    let mut hold = |what: String, few: i64, many: i64| {
        let said = format!("{what}: {few} bytes a child of 200, {many} of 2000");
        eprintln!("{said}");
        if many - few > 2_000 {
            wrong.push(said);
        }
    };
    for (name, body) in PARENTS {
        let (few, many) = (asked_per_child(body, 200), asked_per_child(body, 2000));
        hold(format!("{name}, added"), few.0, many.0);
        hold(format!("{name}, taken out"), few.1, many.1);
    }
    hold(
        "declared".into(),
        asked_per_declared(200),
        asked_per_declared(2000),
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
}
