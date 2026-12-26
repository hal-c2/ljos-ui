//! An incubator belongs to the script that holds it: it goes when the
//! script lets go, and not before (script_owned.rs, incubate.rs).

use crate::support;

use ljos_engine::{ObjectId, Value};
use ljos_runtime::JobPoll;
use support::*;

const SOURCE: &str = r#"import QtQuick
Item {
    id: root
    property var inc: null
    property var kept: []
    property string seen: ""
    property int made: 0
    Component { id: comp; Item { objectName: "kid"; Component.onCompleted: root.made += 1 } }
    function unheld(mode) { comp.incubateObject(root, {}, mode) }
    function inProperty(mode) { inc = comp.incubateObject(root, {}, mode) }
    function inArray(mode) { kept.push(comp.incubateObject(root, {}, mode)) }
    function closed(mode) {
        var i = comp.incubateObject(root, {}, mode)
        i.onStatusChanged = function(s) { root.seen += s + ":" + (i.object !== null) + " " }
    }
    function drop() { inc = null; kept = [] }
    function look() { return inc.status + "|" + (inc.object !== null) + "|" + (inc === inc) }
    function lookKept() { return kept[0].status + "|" + (kept[0].object !== null) }
}
"#;

const SYNCHRONOUS: f64 = 1.0;
const ASYNCHRONOUS: f64 = 0.0;

fn call(h: &Harness, root: ObjectId, f: &str, mode: f64) {
    h.engine
        .invoke_by_name(root, f, &[Value::from(mode)])
        .unwrap();
}

/// Runs the queued incubations to their end, a step at a time.
fn incubate(h: &Harness) {
    for mut job in h.engine.take_incubations() {
        let mut steps = 0;
        while matches!(job.step(&|| true), JobPoll::Yield) {
            steps += 1;
            assert!(steps < 1000, "the job never ends");
        }
    }
}

/// Collects, and destroys what the collection let go of. Before the
/// first script ran there is nothing to collect.
fn collect(h: &Harness) {
    h.engine.collect_garbage();
    h.engine.process_deferred_deletes();
}

fn text(h: &Harness, root: ObjectId, f: &str) -> String {
    h.engine
        .invoke_by_name(root, f, &[])
        .unwrap()
        .to_js_string()
        .to_string()
}

#[test]
fn an_incubator_nobody_kept_goes_and_its_object_stays() {
    for mode in [SYNCHRONOUS, ASYNCHRONOUS] {
        let h = engine();
        let root = h.load(SOURCE);
        collect(&h);
        let before = h.engine.object_count();
        for _ in 0..5 {
            call(&h, root, "unheld", mode);
        }
        incubate(&h);
        assert_eq!(h.num(root, "made"), 5.0, "mode {mode}");
        collect(&h);
        // The five objects are the root's; their incubators are nobody's.
        assert_eq!(h.engine.object_count(), before + 5, "mode {mode}");
        assert!(h.warnings().is_empty());
    }
}

#[test]
fn an_incubator_nobody_kept_still_makes_its_object() {
    let h = engine();
    let root = h.load(SOURCE);
    call(&h, root, "unheld", ASYNCHRONOUS);
    // Collected while loading: the engine holds it until it is done.
    collect(&h);
    assert_eq!(h.num(root, "made"), 0.0);
    incubate(&h);
    assert_eq!(h.num(root, "made"), 1.0);
    assert!(find(&h.engine, root, "kid").is_some());
}

#[test]
fn an_incubator_in_a_property_stays_until_the_property_lets_go() {
    for mode in [SYNCHRONOUS, ASYNCHRONOUS] {
        let h = engine();
        let root = h.load(SOURCE);
        collect(&h);
        let before = h.engine.object_count();
        call(&h, root, "inProperty", mode);
        incubate(&h);
        collect(&h);
        collect(&h);
        assert_eq!(h.engine.object_count(), before + 2, "mode {mode}");
        assert_eq!(text(&h, root, "look"), "1|true|true", "mode {mode}");
        call(&h, root, "drop", mode);
        collect(&h);
        assert_eq!(h.engine.object_count(), before + 1, "mode {mode}");
    }
}

#[test]
fn an_incubator_in_an_array_stays_until_the_array_goes() {
    let h = engine();
    let root = h.load(SOURCE);
    collect(&h);
    let before = h.engine.object_count();
    call(&h, root, "inArray", ASYNCHRONOUS);
    incubate(&h);
    collect(&h);
    assert_eq!(h.engine.object_count(), before + 2);
    assert_eq!(text(&h, root, "lookKept"), "1|true");
    call(&h, root, "drop", ASYNCHRONOUS);
    collect(&h);
    assert_eq!(h.engine.object_count(), before + 1);
}

#[test]
fn a_function_that_closes_over_its_incubator_is_called_and_collected_with_it() {
    let h = engine();
    let root = h.load(SOURCE);
    collect(&h);
    let before = h.engine.object_count();
    for _ in 0..3 {
        call(&h, root, "closed", ASYNCHRONOUS);
    }
    collect(&h);
    incubate(&h);
    assert_eq!(
        h.get(root, "seen").to_js_string().to_string(),
        "1:true 1:true 1:true "
    );
    // The function and the incubator hold each other: only the cycle
    // collector lets them go.
    collect(&h);
    assert_eq!(h.engine.object_count(), before + 3);
    assert!(h.warnings().is_empty());
}

#[test]
fn a_property_given_one_incubator_after_another_holds_the_last_only() {
    let h = engine();
    let root = h.load(SOURCE);
    collect(&h);
    let before = h.engine.object_count();
    for _ in 0..100 {
        call(&h, root, "inProperty", SYNCHRONOUS);
    }
    // Without a collection: the ones let go went as the property was
    // given others, but for the few not yet looked for.
    h.engine.process_deferred_deletes();
    let lingering = h.engine.object_count() - before - 100;
    assert!((1..40).contains(&lingering), "{lingering} incubators");
    collect(&h);
    assert_eq!(h.engine.object_count(), before + 100 + 1);
    assert_eq!(text(&h, root, "look"), "1|true|true");
}

#[test]
fn what_the_scripts_left_behind_is_collected_once_when_the_host_rests() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
    // Cycles, which only the collector frees.
    function litter() {
        for (var i = 0; i < 4000; i++) {
            var a = {}; var b = { a: a }; a.b = b; a.pad = new Array(50).fill(i)
        }
    }
}
"#,
    );
    h.engine.invoke_by_name(root, "litter", &[]).unwrap();
    let before = h.engine.script_memory().unwrap().bytes;
    assert!(h.engine.collect_if_idle());
    let after = h.engine.script_memory().unwrap().bytes;
    assert!(after < before, "{after} !< {before}");
    // Nothing was made since: resting again does nothing.
    assert!(!h.engine.collect_if_idle());
}

/// A collection the host runs as it rests reviews what the Engine holds
/// for scripts, as any collection does, so it covers the faults reported
/// before it: the one owed a fault does not run again.
#[test]
fn a_collection_while_resting_covers_a_fault_reported_before_it() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
    function litter() {
        for (var i = 0; i < 4000; i++) {
            var a = {}; var b = { a: a }; a.b = b; a.pad = new Array(50).fill(i)
        }
    }
}
"#,
    );
    h.engine
        .report_fault(None, ljos_runtime::Fault::Startup("full".into()));
    let seq = h.engine.faults_reported();
    h.engine.invoke_by_name(root, "litter", &[]).unwrap();
    assert!(h.engine.collect_if_idle());
    assert!(!h.engine.collect_for_full_heap(seq));
    // A fault reported after it is owed its own.
    h.engine
        .report_fault(None, ljos_runtime::Fault::Startup("full".into()));
    let later = h.engine.faults_reported();
    h.engine.invoke_by_name(root, "litter", &[]).unwrap();
    assert!(h.engine.collect_for_full_heap(later));
}

const HANDED: &str = r#"import QtQuick
Item {
    id: root
    property var later: null
    property string seen: ""
    signal handed(var thing)
    signal shown(var thing)
    onHanded: thing => later = () => thing.radius
    onShown: thing => seen = "" + thing.radius
    function tell() { return "" + later() }
    function drop() { later = null }
}
"#;

/// Hands a new object, given to the scripts, to `signal` of `root` in
/// one turn, as a signal's value argument is (`Engine::leave_to_scripts`).
fn hand(h: &Harness, root: ObjectId, signal: &str) -> ObjectId {
    let _turn = h.engine.begin_turn(ljos_engine::TurnCause::Host, None);
    let thing = h
        .engine
        .create_native(
            Rectangle {
                radius: 7.0,
                ..Default::default()
            },
            None,
        )
        .unwrap();
    h.engine.give_to_script(thing);
    h.engine
        .emit_by_name(root, signal, &[Value::Object(thing)])
        .unwrap();
    h.engine.leave_to_scripts(thing);
    thing
}

#[test]
fn a_value_a_function_kept_outlives_its_turn_and_goes_with_the_function() {
    let h = engine();
    let root = h.load(HANDED);
    let thing = hand(&h, root, "handed");
    h.engine.process_deferred_deletes();
    collect(&h);
    assert!(h.engine.is_alive(thing));
    assert_eq!(text(&h, root, "tell"), "7");
    h.engine.invoke_by_name(root, "drop", &[]).unwrap();
    collect(&h);
    assert!(!h.engine.is_alive(thing));
}

#[test]
fn a_value_a_handler_only_read_goes_at_the_next_collection() {
    let h = engine();
    let root = h.load(HANDED);
    let thing = hand(&h, root, "shown");
    assert_eq!(h.get(root, "seen").to_js_string().to_string(), "7");
    collect(&h);
    assert!(!h.engine.is_alive(thing));
}

#[test]
fn a_value_an_object_took_as_its_own_goes_with_that_object() {
    for signal in ["handed", "shown"] {
        let h = engine();
        let root = h.load(HANDED);
        let holder = h.engine.create_native(Rectangle::default(), None).unwrap();
        let index = h.engine.signal_index(root, signal).unwrap();
        h.engine
            .connect(root, index, move |e, args| {
                e.adopt(args[0].as_object().unwrap(), holder).unwrap();
            })
            .unwrap();
        let thing = hand(&h, root, signal);
        h.engine.process_deferred_deletes();
        collect(&h);
        assert!(h.engine.is_alive(thing), "{signal}: it is the holder's");
        if signal == "handed" {
            assert_eq!(text(&h, root, "tell"), "7");
        }
        h.engine.invoke_by_name(root, "drop", &[]).unwrap();
        collect(&h);
        assert!(h.engine.is_alive(thing), "{signal}: no script had it");
        h.engine.destroy(holder);
        h.engine.process_deferred_deletes();
        assert!(!h.engine.is_alive(thing));
    }
}

#[test]
fn a_value_one_handler_only_read_is_there_for_the_next_to_keep() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
    id: root
    property var later: null
    property list<QtObject> kept
    property string seen: ""
    signal shown(var thing)
    signal listed(var thing)
    onShown: thing => seen = "" + thing.radius
    onListed: thing => seen = "" + thing.radius
    Connections {
        target: root
        function onShown(thing) { root.later = () => thing.radius }
        function onListed(thing) { root.kept = [thing] }
    }
    function drop() { later = null; kept = [] }
}
"#,
    );
    for signal in ["shown", "listed"] {
        let thing = hand(&h, root, signal);
        assert_eq!(h.get(root, "seen").to_js_string().to_string(), "7");
        h.engine.process_deferred_deletes();
        collect(&h);
        assert!(h.engine.is_alive(thing), "{signal}: the second has it");
        h.engine.invoke_by_name(root, "drop", &[]).unwrap();
        collect(&h);
        assert!(!h.engine.is_alive(thing), "{signal}: nobody has it");
    }
}

#[test]
fn a_value_no_script_was_handed_goes_at_the_end_of_its_turn() {
    let h = engine();
    let root = h.load("import QtQuick\nItem { signal handed(var thing) }\n");
    let thing = hand(&h, root, "handed");
    h.engine.process_deferred_deletes();
    assert!(!h.engine.is_alive(thing));
}
