//! The table of the small set of types is what `ljos_bare_ui` registers, and
//! the small set is part of the whole one.
//!
//! A program for a device with no operating system has the types of
//! `ljos_bare_ui`, which are not those of `ljos_quick`
//! (docs/research/17-size-tiers.md, section 4): other Rust types with the
//! same names and the same meaning. `crates/qt_types/src/ljos_device.txt`
//! says what they are, in the format of `ljos.txt` and written the same way,
//! so that a tool can tell what a device has without a device:
//!
//! ```text
//! LJOS_OWN_TYPES=write cargo test -p ljos_cli --test it -- device_types::
//! ```
//!
//! writes it. Without that, the test fails when the file is not what the
//! types declare now. The table is for tools and tests: nothing a device
//! program links reads it.
//!
//! Each name of the small set is in the whole one too, with the same type
//! and the same default. Where it is not, [`NOT_YET`] says so.

use std::{collections::BTreeMap, fs, path::PathBuf};

use ljos_engine::{
    Engine, MetaObject, MetaRef, MethodInfo, ObjectId, PropertyFlags, PropertyInfo, SignalInfo,
    TypeTag, Value,
};

use super::own_types::{
    Set, Types, WHOLE, engine as whole_engine, first_difference, holds_list, writing,
};

/// The command that writes the table.
const COMMAND: &str = "LJOS_OWN_TYPES=write cargo test -p ljos_cli --test it -- device_types::";

/// What a device has.
const DEVICE: Set = Set {
    header: HEADER,
    handed: &[],
    has_scripts: false,
};

const HEADER: &str = "\
# The small set of types: what a program for a device with no operating system
# has (docs/research/17-size-tiers.md), as `ljos_bare_ui` and the engine
# declare it, in the format of `qt_types` (see that crate's documentation).
#
# Do not edit: `crates/ljos_cli/tests/it/device_types.rs` writes this file from
# a running engine, and fails when it is not what the types declare now.
#
#     LJOS_OWN_TYPES=write cargo test -p ljos_cli --test it -- device_types::
#
# For tools and tests: no program links it. `Qt` has its enums here and none of
# its functions. An engine without scripts has no such object, and which calls
# (`Qt.rgba`) run without one is the compiler's to say.
";

fn committed() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../qt_types/src/ljos_device.txt")
}

/// An engine with the types a device registers. The engine's own modules
/// (`QtQml`) are the same in a build without `std` and `js`: only what some
/// of their members do is left out there.
fn device_engine() -> Engine {
    let engine = Engine::new();
    ljos_bare_ui::register(&engine);
    engine
}

#[test]
fn the_table_of_the_small_set_is_what_its_types_declare() {
    let engine = device_engine();
    let now = Types::new(&engine, DEVICE).written();
    let path = committed();
    if writing() {
        fs::write(&path, now).expect("the table can be written");
        return;
    }
    let committed = fs::read_to_string(&path).expect("the table is committed");
    assert!(
        committed == now,
        "{} is not what a device's types declare now: a type or a member was added, changed or \
         taken away. Write it again with\n\n    {COMMAND}\n\nand commit it. First difference: {}",
        path.display(),
        first_difference(&committed, &now)
    );
}

/// One way a type of the small set is not the whole one's: what of it
/// (`width default`), and how.
type Difference = (String, String);

/// Every name a file finds on a device it finds on the desktop, and it means
/// the same: a program written for the smallest tier is right in every other
/// one. The test fails on a difference [`NOT_YET`] does not list, and on one
/// listed that is gone, so the list only gets shorter.
#[test]
fn the_small_set_is_part_of_the_whole_one() {
    if writing() {
        return;
    }
    let (small_engine, whole_engine) = (device_engine(), whole_engine());
    let small = Types::new(&small_engine, DEVICE);
    let whole = Types::new(&whole_engine, WHOLE);
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    let mut compared = 0;
    for (uri, types) in &small.modules {
        for brought in small_engine.imports_of(uri) {
            if !whole.with_imports(uri).contains(&brought) {
                found.insert(
                    format!("{uri}: import {brought}"),
                    "the whole set's does not".into(),
                );
            }
        }
        for (name, registered) in types {
            let what = format!("{uri}.{name}");
            let Some(there) = whole.visible(uri, name) else {
                found.insert(what, "no type of the whole set's module".into());
                continue;
            };
            let singleton = small_engine.is_singleton_type(uri, name);
            if singleton != whole_engine.is_singleton_type(uri, name) {
                found.insert(format!("{what} singleton"), format!("{singleton} here"));
            }
            let pair = Pair {
                small: (&small_engine, &registered.meta),
                whole: (&whole_engine, &there.meta),
            };
            compared += pair.small.1.properties.len();
            // What a base, or the type this is a face of, says already is
            // that type's difference.
            let said: Vec<Difference> = registered
                .meta
                .chain()
                .skip(1)
                .chain(registered.meta.face_of().map(|of| &**of))
                .filter_map(|under| {
                    let under =
                        small.modules.values().flat_map(BTreeMap::iter).find(
                            |(_, registered)| std::ptr::eq(&raw const *registered.meta, under),
                        )?;
                    let there = whole
                        .visible(uri, under.0)
                        .or_else(|| whole.modules.values().find_map(|types| types.get(under.0)))?;
                    let pair = Pair {
                        small: (&small_engine, &under.1.meta),
                        whole: (&whole_engine, &there.meta),
                    };
                    Some(pair.differences())
                })
                .flatten()
                .collect();
            for (member, how) in pair.differences() {
                if !said.contains(&(member.clone(), how.clone())) {
                    found.insert(format!("{what}.{member}"), how);
                }
            }
        }
    }
    assert!(compared > 500, "only {compared} properties were compared");
    let new: Vec<String> = found
        .iter()
        .filter(|(subject, _)| {
            !NOT_YET
                .iter()
                .any(|(_, known)| known.contains(&subject.as_str()))
        })
        .map(|(subject, how)| format!("{subject}: {how}"))
        .collect();
    assert!(
        new.is_empty(),
        "{} differences between the small set and the whole one that `NOT_YET` does not list. \
         Fix the type in `ljos_bare_ui`, or list it with why it is so:\n{}",
        new.len(),
        new.join("\n")
    );
    let gone: Vec<&str> = NOT_YET
        .iter()
        .flat_map(|(_, subjects)| subjects.iter().copied())
        .filter(|subject| !found.contains_key(*subject))
        .collect();
    assert!(
        gone.is_empty(),
        "no longer differences, so take them out of `NOT_YET`: {gone:#?}"
    );
}

/// One type as each set has it.
#[derive(Clone, Copy)]
struct Pair<'a> {
    small: (&'a Engine, &'a MetaRef),
    whole: (&'a Engine, &'a MetaRef),
}

impl Pair<'_> {
    fn differences(&self) -> Vec<Difference> {
        let mut found = Vec::new();
        self.types("", &mut found);
        if let (Some(small), Some(whole)) = (
            made(self.small.0, self.small.1),
            made(self.whole.0, self.whole.1),
        ) {
            self.defaults("", small, whole, &mut found);
        }
        match (self.small.1.attached, self.whole.1.attached) {
            (Some(small), Some(whole)) => {
                let attached = Pair {
                    small: (self.small.0, &small()),
                    whole: (self.whole.0, &whole()),
                };
                attached.types("(attached).", &mut found);
                if let (Some(small), Some(whole)) = (
                    attached_to_an_item(self.small.0, self.small.1),
                    attached_to_an_item(self.whole.0, self.whole.1),
                ) {
                    attached.defaults("(attached).", small, whole, &mut found);
                }
            }
            (Some(_), None) => found.push(("(attached)".into(), "nothing is, elsewhere".into())),
            (None, _) => {}
        }
        found
    }

    /// What the two declare.
    fn types(&self, of: &str, found: &mut Vec<Difference>) {
        let (small, whole) = (self.small.1, self.whole.1);
        let mut differ = |what: String, small: &str, whole: Option<&str>| {
            let whole = whole.unwrap_or("nothing");
            if small != whole {
                found.push((
                    format!("{of}{what}"),
                    format!("{small} on a device, {whole} elsewhere"),
                ));
            }
        };
        let creatable = |meta: &MetaObject| match meta.create {
            Some(_) => "creatable",
            None => "not creatable",
        };
        if of.is_empty() {
            differ("create".into(), creatable(small), Some(creatable(whole)));
        }
        let default = |meta: &MetaObject| {
            let property = meta.default_property();
            property.map_or_else(|| "none".to_owned(), ToString::to_string)
        };
        differ("default".into(), &default(small), Some(&default(whole)));
        for base in small.chain().skip(1) {
            if !whole.inherits_name(&base.name) {
                differ(format!("inherits {}", base.name), "does", Some("does not"));
            }
        }
        for property in &small.properties {
            let there = whole.properties.iter().find(|p| p.name == property.name);
            differ(
                format!("{} type", property.name),
                &property_words(property),
                there.map(|p| property_words(p)).as_deref(),
            );
        }
        for signal in &small.signals {
            let there = whole.signals.iter().find(|s| s.name == signal.name);
            differ(
                format!("{} signal", signal.name),
                &signal_words(signal),
                there.map(|s| signal_words(s)).as_deref(),
            );
        }
        for method in &small.methods {
            // A name may be several methods, told apart by their arguments.
            let words = method_words(method);
            let mut there = whole.methods.iter().filter(|m| m.name == method.name);
            let same = there.clone().any(|m| method_words(m) == words);
            if !same {
                differ(
                    format!("{} method", method.name),
                    &words,
                    there.next().map(|m| method_words(m)).as_deref(),
                );
            }
        }
        for enumeration in &small.enums {
            let there = whole.enums.iter().find(|e| e.name == enumeration.name);
            for (key, number) in &enumeration.keys {
                let there = there.and_then(|e| e.keys.iter().find(|(k, _)| k == key));
                differ(
                    format!("{}.{key}", enumeration.name),
                    &number.to_string(),
                    there.map(|(_, number)| number.to_string()).as_deref(),
                );
            }
        }
    }

    /// What the properties of the two objects are when nothing gave them a
    /// value. The objects are not complete: what a type works out as its
    /// component completes is what it does, not what it declares.
    fn defaults(&self, of: &str, small: ObjectId, whole: ObjectId, found: &mut Vec<Difference>) {
        for property in &self.small.1.properties {
            let whole_meta = self.whole.1;
            if !whole_meta
                .properties
                .iter()
                .any(|p| p.name == property.name)
            {
                continue;
            }
            let here = self.small.0.read_by_name(small, &property.name);
            let there = self.whole.0.read_by_name(whole, &property.name);
            let (a, b) = (shown(self.small.0, &here), shown(self.whole.0, &there));
            if here != there && a != b {
                found.push((
                    format!("{of}{} default", property.name),
                    format!("{a} on a device, {b} elsewhere"),
                ));
            }
        }
    }
}

fn made(engine: &Engine, meta: &MetaRef) -> Option<ObjectId> {
    meta.create?;
    let made = engine.create(meta.clone(), None);
    Some(made.unwrap_or_else(|error| panic!("a {} is made: {error}", meta.name)))
}

/// What the type attaches to an `Item`.
fn attached_to_an_item(engine: &Engine, meta: &MetaRef) -> Option<ObjectId> {
    let item = engine.lookup_type("QtQuick", "Item")?;
    engine.attached_object(made(engine, &item)?, meta).ok()
}

/// A value as a difference names it. An object is another one in each
/// engine, so it is told by its type.
fn shown(engine: &Engine, value: &Value) -> String {
    match value {
        Value::Object(id) => engine
            .meta_of(*id)
            .map_or_else(|| "null".to_owned(), |meta| format!("a {}", meta.name)),
        Value::List(items) => {
            let items: Vec<String> = items.iter().map(|item| shown(engine, item)).collect();
            format!("[{}]", items.join(", "))
        }
        Value::Js(_) => "a script's value".to_owned(),
        value => format!("{value:?}"),
    }
}

/// A type by its name alone. A module is not asked: `Ljos.Ui.Item` and
/// `QtQuick.Item` are one type, and whoever holds an enum may name whose it
/// is (`Item.TransformOrigin`). What a group is called no file says.
fn type_word(ty: &TypeTag) -> String {
    match ty {
        TypeTag::Group(_) => "group".to_owned(),
        TypeTag::List(Some(of)) => format!("list<{}>", last_word(of)),
        ty => last_word(&ty.name()).to_owned(),
    }
}

fn last_word(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

fn property_words(property: &PropertyInfo) -> String {
    let mut words = type_word(&property.ty);
    if let Some(holds) = &property.holds {
        words.push_str(&format!(" of {}", last_word(holds)));
    }
    if holds_list(property) {
        words.push_str(" list");
    }
    for (flag, word) in [
        (PropertyFlags::READONLY, " readonly"),
        (PropertyFlags::REQUIRED, " required"),
        (PropertyFlags::SEALED, " final"),
    ] {
        if property.flags.contains(flag) {
            words.push_str(word);
        }
    }
    if property.reset.is_some() {
        words.push_str(" reset");
    }
    words
}

fn arguments(params: &[(ljos_engine::Atom, TypeTag)]) -> String {
    let words: Vec<String> = params
        .iter()
        .map(|(name, ty)| format!("{name}: {}", type_word(ty)))
        .collect();
    format!("({})", words.join(", "))
}

fn signal_words(signal: &SignalInfo) -> String {
    arguments(&signal.params)
}

/// The names of a method's arguments are its own: nothing is called by them.
fn method_words(method: &MethodInfo) -> String {
    let words: Vec<String> = method.params.iter().map(|(_, ty)| type_word(ty)).collect();
    format!("({}): {}", words.join(", "), type_word(&method.ret))
}

/// Where the small set is not the whole one's today, by what is so of the
/// device's. One declaration for both sets is what ends them (#2013).
const NOT_YET: &[(&str, &[&str])] = &[
    (
        "an object is taken without asking its type, so another one is let through",
        &[
            "Ljos.Layout.Column.add type",
            "Ljos.Layout.Column.move type",
            "Ljos.Layout.Column.populate type",
            "Ljos.Layout.Flow.add type",
            "Ljos.Layout.Flow.move type",
            "Ljos.Layout.Flow.populate type",
            "Ljos.Layout.Grid.add type",
            "Ljos.Layout.Grid.move type",
            "Ljos.Layout.Grid.populate type",
            "Ljos.Layout.Row.add type",
            "Ljos.Layout.Row.move type",
            "Ljos.Layout.Row.populate type",
            "Ljos.Ui.Accessible.(attached).labelFor type",
            "Ljos.Ui.Accessible.(attached).labelledBy type",
            "Ljos.Ui.Behavior.animation type",
            "Ljos.Ui.Item.parent type",
            "Ljos.Ui.MultiEffect.maskSource type",
            "Ljos.Ui.MultiEffect.source type",
            "Ljos.Ui.ShapePath.fillGradient type",
            "Ljos.Ui.ShapePath.fillItem type",
            "Ljos.Ui.ViewTransition.(attached).item type",
            "QtQuick.Accessible.(attached).labelFor type",
            "QtQuick.Accessible.(attached).labelledBy type",
            "QtQuick.Behavior.animation type",
            "QtQuick.Column.add type",
            "QtQuick.Column.move type",
            "QtQuick.Column.populate type",
            "QtQuick.DragHandler.parent type",
            "QtQuick.DragHandler.target type",
            "QtQuick.Effects.MultiEffect.maskSource type",
            "QtQuick.Effects.MultiEffect.source type",
            "QtQuick.Flow.add type",
            "QtQuick.Flow.move type",
            "QtQuick.Flow.populate type",
            "QtQuick.Grid.add type",
            "QtQuick.Grid.move type",
            "QtQuick.Grid.populate type",
            "QtQuick.Item.parent type",
            "QtQuick.Row.add type",
            "QtQuick.Row.move type",
            "QtQuick.Row.populate type",
            "QtQuick.Shapes.ShapePath.fillGradient type",
            "QtQuick.Shapes.ShapePath.fillItem type",
            "QtQuick.TapHandler.parent type",
            "QtQuick.TapHandler.target type",
            "QtQuick.ViewTransition.(attached).item type",
            "QtQuick.WheelHandler.parent type",
            "QtQuick.WheelHandler.target type",
        ],
    ),
    (
        "no component of a device's is stopped from declaring the name again",
        &[
            "Ljos.Ui.Item.activeFocus type",
            "Ljos.Ui.Item.activeFocusOnTab type",
            "Ljos.Ui.Item.anchors type",
            "Ljos.Ui.Item.baseline type",
            "Ljos.Ui.Item.bottom type",
            "Ljos.Ui.Item.focus type",
            "Ljos.Ui.Item.height type",
            "Ljos.Ui.Item.horizontalCenter type",
            "Ljos.Ui.Item.layer type",
            "Ljos.Ui.Item.left type",
            "Ljos.Ui.Item.opacity type",
            "Ljos.Ui.Item.right type",
            "Ljos.Ui.Item.top type",
            "Ljos.Ui.Item.verticalCenter type",
            "Ljos.Ui.Item.visible type",
            "Ljos.Ui.Item.width type",
            "Ljos.Ui.Item.x type",
            "Ljos.Ui.Item.y type",
            "Ljos.Ui.Item.z type",
            "QtQuick.Item.activeFocus type",
            "QtQuick.Item.activeFocusOnTab type",
            "QtQuick.Item.anchors type",
            "QtQuick.Item.baseline type",
            "QtQuick.Item.bottom type",
            "QtQuick.Item.focus type",
            "QtQuick.Item.height type",
            "QtQuick.Item.horizontalCenter type",
            "QtQuick.Item.layer type",
            "QtQuick.Item.left type",
            "QtQuick.Item.opacity type",
            "QtQuick.Item.right type",
            "QtQuick.Item.top type",
            "QtQuick.Item.verticalCenter type",
            "QtQuick.Item.visible type",
            "QtQuick.Item.width type",
            "QtQuick.Item.x type",
            "QtQuick.Item.y type",
            "QtQuick.Item.z type",
        ],
    ),
    (
        "the positioners are the layouts, with what a layout has besides",
        &[
            "QtQuick.Column.inherits Arrangement",
            "QtQuick.Column.inherits Layout",
            "QtQuick.Column.layoutDirection type",
            "QtQuick.Column.layoutDirectionChanged signal",
            "QtQuick.Column.spread type",
            "QtQuick.Column.spreadChanged signal",
            "QtQuick.Grid.columnSpacing default",
            "QtQuick.Grid.columns default",
            "QtQuick.Grid.horizontalItemAlignment default",
            "QtQuick.Grid.horizontalItemAlignment type",
            "QtQuick.Grid.inherits Arrangement",
            "QtQuick.Grid.inherits Layout",
            "QtQuick.Grid.rowSpacing default",
            "QtQuick.Grid.rows default",
            "QtQuick.Grid.spread type",
            "QtQuick.Grid.spreadChanged signal",
            "QtQuick.Grid.verticalItemAlignment default",
            "QtQuick.Grid.verticalItemAlignment type",
            "QtQuick.Row.inherits Arrangement",
            "QtQuick.Row.inherits Layout",
            "QtQuick.Row.spread type",
            "QtQuick.Row.spreadChanged signal",
        ],
    ),
    (
        "the implicit size of a positioner can be written",
        &[
            "Ljos.Layout.Flow.implicitHeight type",
            "Ljos.Layout.Flow.implicitWidth type",
            "QtQuick.Column.implicitHeight type",
            "QtQuick.Column.implicitWidth type",
            "QtQuick.Flow.implicitHeight type",
            "QtQuick.Flow.implicitWidth type",
            "QtQuick.Grid.implicitHeight type",
            "QtQuick.Grid.implicitWidth type",
            "QtQuick.Row.implicitHeight type",
            "QtQuick.Row.implicitWidth type",
        ],
    ),
    (
        "the handlers share a base with what only some of them have elsewhere",
        &[
            "Ljos.Ui.Wheel.buttons type",
            "Ljos.Ui.Wheel.buttonsChanged signal",
            "QtQuick.TapHandler.active type",
            "QtQuick.TapHandler.activeChanged signal",
            "QtQuick.TapHandler.inherits PointerHandler",
            "QtQuick.WheelHandler.acceptedButtons type",
            "QtQuick.WheelHandler.acceptedButtonsChanged signal",
            "QtQuick.WheelHandler.dragThreshold type",
            "QtQuick.WheelHandler.dragThresholdChanged signal",
            "QtQuick.WheelHandler.inherits PointerHandler",
        ],
    ),
    (
        "a handler takes no objects inside it",
        &[
            "QtQuick.DragHandler.default",
            "QtQuick.TapHandler.default",
            "QtQuick.WheelHandler.default",
        ],
    ),
    (
        "the property cannot be set back to `undefined`",
        &[
            "Ljos.Ui.Item.antialiasing type",
            "QtQuick.DragHandler.dragThreshold type",
            "QtQuick.Item.antialiasing type",
            "QtQuick.TapHandler.dragThreshold type",
            "QtQuick.TapHandler.longPressThreshold type",
        ],
    ),
    (
        "the desktop's names no second argument",
        &[
            "QtQuick.TapHandler.doubleTapped signal",
            "QtQuick.TapHandler.singleTapped signal",
            "QtQuick.TapHandler.tapped signal",
        ],
    ),
    (
        "the list of an item's objects says that it changed",
        &[
            "Ljos.Ui.Item.dataChanged signal",
            "QtQuick.Item.dataChanged signal",
        ],
    ),
];
