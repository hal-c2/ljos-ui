//! Tests of a program's own native types and the natives that take the API's names.

use super::*;

/// A program's own module `Studio.Kit`: `Tone` with a `color` of its own,
/// `Swatch` built on Qt's `Rectangle`, the singleton `Look` holding a
/// `Palette` of `Tone`s and a `Swatch`, `Meter` with a `size`, and `Rows`
/// built on Qt's `Repeater`. And
/// `Studio.Print`, `Studio.Press`, `Studio.Clock` and `Studio.Choose`, whose types are named
/// as Qt's are, and `Studio.Touch`, whose type is named as Ljós's is.
struct Kit;

/// A type's name, whether it is a singleton, the toolkit type it is built
/// on, and its properties with the type of the object each holds.
type KitType = (
    &'static str,
    bool,
    Option<&'static str>,
    &'static [(&'static str, Option<&'static str>)],
);

const KIT: &[KitType] = &[
    ("Tone", false, None, &[("color", None), ("label", None)]),
    ("Palette", false, None, &[("accent", Some("Tone"))]),
    ("Swatch", false, Some("Rectangle"), &[("label", None)]),
    (
        "Look",
        true,
        None,
        &[("palette", Some("Palette")), ("card", Some("Swatch"))],
    ),
    ("Meter", false, None, &[("size", None)]),
    ("Rows", false, Some("Repeater"), &[]),
];

/// A `Text` with no `color`, a `MouseArea` and a `Button` with one, built
/// on nothing of the toolkit's.
const PRINT: &[KitType] = &[
    ("Text", false, None, &[("text", None)]),
    ("MouseArea", false, None, &[("pressed", None)]),
    ("Button", false, None, &[("text", None), ("color", None)]),
];

/// A `Text` with a `color`.
const PRESS: &[KitType] = &[("Text", false, None, &[("text", None), ("color", None)])];

/// A `Timer` with a `color`, which Qt's has not.
const CLOCK: &[KitType] = &[("Timer", false, None, &[("interval", None), ("color", None)])];

/// A `PointerArea`, which QtQuick has not and `Ljos.Ui` has.
const TOUCH: &[KitType] = &[("PointerArea", false, None, &[("pressed", None)])];

/// An item named as Qt's `DelegateChooser` is, built on `Item`.
const CHOOSE: &[KitType] = &[("DelegateChooser", false, Some("Item"), &[])];

const MODULES: &[(&str, &[KitType])] = &[
    ("Studio.Kit", KIT),
    ("Studio.Print", PRINT),
    ("Studio.Press", PRESS),
    ("Studio.Clock", CLOCK),
    ("Studio.Touch", TOUCH),
    ("Studio.Choose", CHOOSE),
];

/// A type of `MODULES` is its module's place times this, plus its own.
const MODULE_STRIDE: u32 = 100;

fn kit_type(ty: Native) -> &'static KitType {
    let (_, types) = MODULES[(ty.0 / MODULE_STRIDE) as usize];
    &types[(ty.0 % MODULE_STRIDE) as usize]
}

impl Natives for Kit {
    fn has_module(&self, uri: &str) -> bool {
        MODULES.iter().any(|(m, _)| *m == uri)
    }

    fn module_type(&self, uri: &str, name: &str) -> Option<Native> {
        let module = MODULES.iter().position(|(m, _)| *m == uri)?;
        let at = MODULES[module].1.iter().position(|(n, ..)| *n == name)?;
        Some(Native(module as u32 * MODULE_STRIDE + at as u32))
    }

    fn name(&self, ty: Native) -> String {
        kit_type(ty).0.to_string()
    }

    fn is_singleton(&self, ty: Native) -> bool {
        kit_type(ty).1
    }

    fn has_member(&self, ty: Native, name: &str) -> bool {
        let name = name.strip_suffix("Changed").unwrap_or(name);
        self.property(ty, name).is_some()
    }

    fn property(&self, ty: Native, name: &str) -> Option<Holds> {
        let (_, held) = kit_type(ty).3.iter().find(|(n, _)| *n == name)?;
        Some(match held {
            Some(held) => Holds::Native(self.module_type("Studio.Kit", held)?),
            None => Holds::Value,
        })
    }

    fn toolkit_base(&self, ty: Native) -> Option<(String, String)> {
        let base = kit_type(ty).2?;
        Some(("QtQuick".to_string(), base.to_string()))
    }
}

fn with_kit(source: &str) -> Outcome {
    lower(
        source,
        &Styled {
            locals: &no_locals,
            style: CONTROLS_STYLE,
            natives: Some(&Kit),
        },
    )
}

#[test]
fn a_module_of_the_programs_own_types_is_lowered_with_its_import_as_written() {
    let Outcome::Lowered(done) = with_kit(
        "import QtQuick\nimport Studio.Kit 1.0\nRectangle { color: \"red\"; Swatch { label: \"Sea\"; radius: 4 } }\n",
    ) else {
        panic!("not lowered");
    };
    assert_eq!(
        done.text,
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Studio.Kit 1.0\nRectangle { fill: \"red\"; Swatch { label: \"Sea\"; radius: 4 } }\n"
    );
    // Without the description it is not known what the module's types are.
    let Outcome::Kept(kept) = lower(
        "import QtQuick\nimport Studio.Kit 1.0\nItem { }\n",
        &no_locals,
    ) else {
        panic!("lowered");
    };
    assert!(kept.to_string().contains("the program's own"), "{}", kept);
}

#[test]
fn a_singletons_members_are_typed_by_what_they_hold() {
    let Outcome::Lowered(done) = with_kit(
        "import QtQuick\nimport Studio.Kit\nRectangle { color: Look.palette.accent.color\n  Tone { id: tone; onColorChanged: {} }\n  property color seen: tone.color }\n",
    ) else {
        panic!("not lowered");
    };
    assert!(
        done.text.contains("fill: Look.palette.accent.color"),
        "{}",
        done.text
    );
    assert!(done.text.contains("onColorChanged"), "{}", done.text);
    assert!(done.text.contains("seen: tone.color"), "{}", done.text);
}

/// `Studio.Kit` as though its types were Ljós's own, built on Ljós's face
/// of the toolkit's.
struct LjosKit;

impl Natives for LjosKit {
    fn has_module(&self, uri: &str) -> bool {
        Kit.has_module(uri)
    }

    fn module_type(&self, uri: &str, name: &str) -> Option<Native> {
        Kit.module_type(uri, name)
    }

    fn name(&self, ty: Native) -> String {
        Kit.name(ty)
    }

    fn is_singleton(&self, ty: Native) -> bool {
        Kit.is_singleton(ty)
    }

    fn has_member(&self, ty: Native, name: &str) -> bool {
        Kit.has_member(ty, name)
    }

    fn property(&self, ty: Native, name: &str) -> Option<Holds> {
        Kit.property(ty, name)
    }

    fn toolkit_base(&self, ty: Native) -> Option<(String, String)> {
        Kit.toolkit_base(ty)
    }

    fn has_ljos_names(&self, _ty: Native) -> bool {
        true
    }
}

#[test]
fn a_name_ljos_renames_on_the_base_of_a_type_of_ljos_s_own_is_renamed() {
    let Outcome::Lowered(done) = lower(
        "import QtQuick\nimport Studio.Kit\nItem { Swatch { id: s; color: \"red\" }\n  property color c: s.color }\n",
        &Styled {
            locals: &no_locals,
            style: CONTROLS_STYLE,
            natives: Some(&LjosKit),
        },
    ) else {
        panic!("not lowered");
    };
    assert!(
        done.text.contains("Swatch { id: s; fill: \"red\" }"),
        "{}",
        done.text
    );
    assert!(done.text.contains("c: s.fill"), "{}", done.text);
}

#[test]
fn a_name_ljos_renames_on_a_native_types_toolkit_base_keeps_the_file() {
    for (body, at) in [
        ("Item { Swatch { color: \"red\" } }", "color: \"red\""),
        ("Item { Swatch { onColorChanged: {} } }", "onColorChanged"),
        ("Text { color: Look.card.color }", "color }"),
        (
            "Item { Swatch { id: s }\n  property color c: s.color }",
            "color }",
        ),
    ] {
        let source = format!("import QtQuick\nimport Studio.Kit\n{body}\n");
        let Outcome::Kept(kept) = with_kit(&source) else {
            panic!("lowered: {body}");
        };
        assert!(
            kept.to_string()
                .contains("is Rectangle's, which Ljos.Ui calls `fill"),
            "{body}: {}",
            kept
        );
        assert_eq!(kept.at, source.find(at).unwrap(), "{body}");
    }
}

#[test]
fn a_type_the_description_lacks_keeps_the_file() {
    let Outcome::Kept(kept) = with_kit("import QtQuick\nimport Studio.Kit\nItem { Gauge { } }\n")
    else {
        panic!("lowered");
    };
    assert_eq!(
        kept.to_string(),
        "`Gauge` is neither a file beside it nor a type of `Studio.Kit` as the program describes it"
    );
    // A file beside it is no type of the module.
    let locals = |name: &str| (name == "Gauge").then(|| root_of("Item", &[]));
    let Outcome::Lowered(_) = lower(
        "import QtQuick\nimport Studio.Kit\nItem { Gauge { } }\n",
        &Styled {
            locals: &locals,
            style: CONTROLS_STYLE,
            natives: Some(&Kit),
        },
    ) else {
        panic!("not lowered");
    };
}

/// What `source` is lowered to.
fn lowered_with_kit(source: &str) -> String {
    match with_kit(source) {
        Outcome::Lowered(done) => done.text,
        other => panic!("not lowered: {other:?}\n{source}"),
    }
}

#[test]
fn a_native_type_imported_after_qtquick_shadows_qts_type_of_its_name() {
    // The program's `Text` has no `color`: the root's is read, which is
    // `fill`. Qt's has one, which stays.
    let body = "Rectangle { color: \"red\"; Text { text: color } }\n";
    let after = lowered_with_kit(&format!("import QtQuick\nimport Studio.Print\n{body}"));
    assert!(after.contains("Text { text: fill }"), "{after}");
    let before = lowered_with_kit(&format!("import Studio.Print\nimport QtQuick\n{body}"));
    assert!(before.contains("Text { text: color }"), "{before}");
    // A type Ljós renames is renamed only where it is Qt's.
    let body = "Item { MouseArea { } }\n";
    let after = lowered_with_kit(&format!("import QtQuick\nimport Studio.Print\n{body}"));
    assert!(after.contains("MouseArea { }"), "{after}");
    let before = lowered_with_kit(&format!("import Studio.Print\nimport QtQuick\n{body}"));
    assert!(before.contains("PointerArea { }"), "{before}");
}

#[test]
fn a_native_type_imported_after_the_controls_shadows_their_type_of_its_name() {
    // The program's `Button` has a `color`, which stays; Qt's has none, so
    // the root's is read, which is `fill`.
    let body = "Rectangle { color: \"red\"; Button { text: color } }\n";
    let after = lowered_with_kit(&format!(
        "import QtQuick\nimport QtQuick.Controls.Basic\nimport Studio.Print\n{body}"
    ));
    assert!(after.contains("Button { text: color }"), "{after}");
    let before = lowered_with_kit(&format!(
        "import QtQuick\nimport Studio.Print\nimport QtQuick.Controls.Basic\n{body}"
    ));
    assert!(before.contains("Button { text: fill }"), "{before}");
}

/// A key read off a type is checked against the type its name holds:
/// Qt's control where the controls are imported after a native type of
/// that name, and not where the native type is imported last.
#[test]
fn a_key_of_a_control_a_native_type_has_the_name_of_is_checked_on_the_type_imported_last() {
    let body = "Item { property int k: Button.ClickFocus }\n";
    let controls_last = with_kit(&format!(
        "import QtQuick\nimport Studio.Print\nimport QtQuick.Controls.Basic\n{body}"
    ));
    assert!(
        matches!(
            &controls_last,
            Outcome::Kept(Kept { cause: Cause::NotAKey { ty, key }, .. })
                if ty == "Button" && key == "ClickFocus"
        ),
        "{controls_last:?}"
    );
    let native_last = with_kit(&format!(
        "import QtQuick\nimport QtQuick.Controls.Basic\nimport Studio.Print\n{body}"
    ));
    assert!(
        !matches!(
            &native_last,
            Outcome::Kept(Kept {
                cause: Cause::NotAKey { .. },
                ..
            })
        ),
        "{native_last:?}"
    );
}

#[test]
fn of_two_native_modules_with_a_types_name_the_last_imported_has_it() {
    let body = "Rectangle { color: \"red\"; Text { text: color } }\n";
    // `Studio.Press`'s `Text` has a `color`; `Studio.Print`'s has none.
    let press_last = lowered_with_kit(&format!(
        "import QtQuick\nimport Studio.Print\nimport Studio.Press\n{body}"
    ));
    assert!(press_last.contains("Text { text: color }"), "{press_last}");
    let print_last = lowered_with_kit(&format!(
        "import QtQuick\nimport Studio.Press\nimport Studio.Print\n{body}"
    ));
    assert!(print_last.contains("Text { text: fill }"), "{print_last}");
}

#[test]
fn a_file_beside_it_imported_after_a_native_module_shadows_the_native_type() {
    // The directory's `Text` is a Rectangle, whose `color` is `fill`;
    // `Studio.Press`'s keeps its own.
    let locals = |from: Imported<'_>, name: &str| {
        (from == Imported::Dir("parts") && name == "Text").then(|| root_of("Rectangle", &[]))
    };
    struct Parts<'a>(&'a dyn Fn(Imported<'_>, &str) -> Option<Root>);
    impl Locals for Parts<'_> {
        fn root(&self, _: &str) -> Option<Root> {
            None
        }
        fn imported(&self, from: Imported<'_>, name: &str) -> Option<Root> {
            (self.0)(from, name)
        }
        fn controls_style(&self) -> Option<&str> {
            Some(CONTROLS_STYLE)
        }
        fn natives(&self) -> Option<&dyn Natives> {
            Some(&Kit)
        }
    }
    let body = "Item { Text { text: color } }\n";
    let Outcome::Lowered(done) = lower(
        &format!("import QtQuick\nimport Studio.Press\nimport \"parts\"\n{body}"),
        &Parts(&locals),
    ) else {
        panic!("not lowered");
    };
    assert!(done.text.contains("Text { text: fill }"), "{}", done.text);
}

/// `Timer` is `QtQml`'s own, which `QtQuick` only brings: the program's is
/// found before it unless `QtQml` itself is imported later.
#[test]
fn a_native_timer_is_found_by_its_place_among_qtquick_and_qtqml() {
    // The program's `Timer` has a `color`; Qt's has none, so the root's is
    // read, which is `fill`.
    let body = "Rectangle { color: \"red\"; Timer { interval: color } }\n";
    let after = lowered_with_kit(&format!(
        "import QtQuick\nimport QtQml\nimport Studio.Clock\n{body}"
    ));
    assert!(after.contains("Timer { interval: color }"), "{after}");
    let before = lowered_with_kit(&format!(
        "import Studio.Clock\nimport QtQuick\nimport QtQml\n{body}"
    ));
    assert!(before.contains("Timer { interval: fill }"), "{before}");
    assert!(before.contains("import Ljos.Core"), "{before}");
    let brought = lowered_with_kit(&format!(
        "import QtQml\nimport Studio.Clock\nimport QtQuick\n{body}"
    ));
    assert!(brought.contains("Timer { interval: color }"), "{brought}");
    // Without `QtQml`, `Ljos.Core` takes `QtQuick`'s line, after it.
    let Outcome::Kept(kept) = with_kit(&format!("import Studio.Clock\nimport QtQuick\n{body}"))
    else {
        panic!("lowered");
    };
    assert_eq!(
        kept.to_string(),
        "`Timer` is one of the program's own types, and Ljos.Core, which the lowered file imports, has a `Timer` that would be found first"
    );
}

/// The dialogs and the controls lower to one module, on the first one's
/// line: a type of the program's own imported between them would be found
/// before the control.
#[test]
fn a_native_type_between_two_imports_that_lower_to_one_keeps_the_file() {
    let Outcome::Kept(kept) = with_kit(
        "import QtQuick\nimport QtQuick.Dialogs\nimport Studio.Print\nimport QtQuick.Controls.Basic\nItem { Button { } }\n",
    ) else {
        panic!("lowered");
    };
    assert_eq!(
        kept.to_string(),
        "`Button` is Qt's, but in the lowered file the program's `Button`, imported after the line Ljos.Controls.Basic takes, would be found first"
    );
}

/// A name no Qt import has is the program's, but `Ljos.Ui`'s where the
/// lowered file's `import Ljos.Ui` comes after the program's import.
#[test]
fn a_native_type_a_ljos_module_imported_after_it_has_keeps_the_file() {
    let body = "Item { PointerArea { } }\n";
    let after = lowered_with_kit(&format!("import QtQuick\nimport Studio.Touch\n{body}"));
    assert!(after.contains("PointerArea { }"), "{after}");
    let Outcome::Kept(kept) = with_kit(&format!("import Studio.Touch\nimport QtQuick\n{body}"))
    else {
        panic!("lowered");
    };
    assert_eq!(
        kept.to_string(),
        "`PointerArea` is one of the program's own types, and Ljos.Ui, which the lowered file imports, has a `PointerArea` that would be found first"
    );
}

/// Qt attaches `Drag` to an item, so off one of the program's types built
/// on one it is Ljós's `DragSource`; off one built on nothing of the
/// toolkit's it is not known to be Qt's.
#[test]
fn an_attached_drag_read_off_a_native_type_is_an_items_where_it_is_built_on_one() {
    let lowered = lowered_with_kit(
        "import QtQuick\nimport Studio.Kit\nItem { Swatch { id: s }\n property bool on: s.Drag.active }\n",
    );
    assert!(lowered.contains("s.DragSource.active"), "{lowered}");
    let Outcome::Kept(kept) = with_kit(
        "import QtQuick\nimport Studio.Kit\nItem { Tone { id: t }\n property bool on: t.Drag.active }\n",
    ) else {
        panic!("lowered");
    };
    assert_eq!(
        kept.to_string(),
        "`.Drag` is read off one of the program's own types, built on no type of the toolkit's, and only an item's is Qt's attached `Drag`"
    );
}

// Ljós's own modules imported beside Qt's, where the caller describes no
// types of the program's: their types are Ljós's API already, so the
// import is carried over and the rest is lowered.

/// A shell's `Ljos.Blocks` beside QtQuick: the import and its `Slot`
/// stay as they are written.
#[test]
fn a_shell_of_blocks_beside_qt_s_is_lowered() {
    assert_eq!(
        lowered("import QtQuick\nimport Ljos.Blocks\nColumn { Slot { name: \"x\" } }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Layout\nimport Ljos.Blocks\nColumn { Slot { name: \"x\" } }\n"
    );
}

/// What a type of Ljós's own sets is in Ljós's names already: a
/// `Contribution`'s `order` and a `Slot`'s `width` are not Qt's to rename,
/// while the `Rectangle` inside is QtQuick's and is.
#[test]
fn what_a_type_of_ljos_s_own_sets_is_kept_and_qt_s_lowered() {
    assert_eq!(
        lowered(
            "import QtQuick\nimport Ljos.Blocks\nItem {\n  Slot { name: \"tools\"; width: 10 }\n  Contribution { slot: \"tools\"; order: 1\n    Rectangle { color: \"red\" } }\n}\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Blocks\nItem {\n  Slot { name: \"tools\"; width: 10 }\n  Contribution { slot: \"tools\"; order: 1\n    Rectangle { fill: \"red\" } }\n}\n"
    );
}

/// Any module Ljós's table describes is its own, not only `Ljos.Blocks`.
#[test]
fn a_design_singleton_beside_qt_s_is_lowered() {
    let text = lowered("import QtQuick\nimport Ljos.Design\nRectangle { width: Spacing.md }\n");
    assert!(text.contains("import Ljos.Design\n"), "{text}");
    assert!(text.contains("Spacing.md"), "{text}");
}

/// A module Ljós's table does not have is not Ljós's, whatever its name
/// starts with, and is not known.
#[test]
fn a_module_ljos_has_not_is_kept() {
    assert!(
        kept_for("import QtQuick\nimport Ljos.Nowhere\nItem { }\n").contains("not lowered yet")
    );
}

/// A Ljós module the pass writes for Qt's, imported beside them, keeps the
/// file: its `Rectangle` would stand for QtQuick's, whose `color` would
/// then not be renamed, and the lowered file would import it twice.
#[test]
fn a_ljos_module_the_pass_writes_beside_qt_s_keeps_the_file() {
    assert_eq!(
        cause_of("import QtQuick\nimport Ljos.Ui\nRectangle { color: \"red\" }\n"),
        Cause::ImportsWhatItLowersTo {
            uri: "Ljos.Ui".into()
        }
    );
    assert_eq!(
        cause_of("import Ljos.Layout\nimport QtQuick\nColumn { }\n"),
        Cause::ImportsWhatItLowersTo {
            uri: "Ljos.Layout".into()
        }
    );
    // A file in Ljós's API alone has nothing to lower.
    assert_eq!(
        lower("import Ljos.Ui\nRectangle { fill: \"red\" }\n", &no_locals),
        Outcome::Unchanged
    );
}

/// `Ljos.Core` beside Qt's modules is the import the lowered file has:
/// its types of Qt's names are Qt's (`Timer` is QtQml's), so none stands
/// for another, and the lowered file imports it once.
#[test]
fn ljos_core_beside_qt_s_is_the_import_the_lowered_file_has() {
    assert_eq!(
        lowered("import QtQuick\nimport Ljos.Core\nItem { Timer { } }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Core\nItem { Timer { } }\n"
    );
    let text = lowered("import Ljos.Core\nimport QtQml\nQtObject { }\n");
    assert_eq!(text.matches("import Ljos.Core").count(), 1, "{text}");
}

/// A `Slot` is an item as Ljós's table writes it, built on `QtQuick.Item`:
/// what is read or set on one is as on an `Item`. A name neither has is
/// left as it is on both, for the checker to name; an attached `Drag` read
/// off one is Ljós's `DragSource`, as off an item.
#[test]
fn a_slot_is_lowered_as_the_item_it_is_built_on() {
    let item = lowered("import QtQuick\nItem { Item { bogus: 1 } }\n");
    let slot = lowered("import QtQuick\nimport Ljos.Blocks\nItem { Slot { bogus: 1 } }\n");
    assert!(item.ends_with("Item { Item { bogus: 1 } }\n"), "{item}");
    assert!(slot.ends_with("Item { Slot { bogus: 1 } }\n"), "{slot}");
    let drag = lowered(
        "import QtQuick\nimport Ljos.Blocks\nItem { Slot { id: s }\n property bool on: s.Drag.active }\n",
    );
    assert!(drag.contains("s.DragSource.active"), "{drag}");
}

/// An object of the program's own type hides what its description says it
/// has, and nothing else: `Tone` has no `rgba`, so `Qt.rgba` is lowered.
#[test]
fn an_object_of_the_programs_own_type_hides_only_its_members() {
    let Outcome::Lowered(done) = with_kit(
        "import QtQuick\nimport Studio.Kit\nItem { Tone { } property color c: Qt.rgba(1, 0, 0, 1) }\n",
    ) else {
        panic!("not lowered");
    };
    assert!(done.text.contains("c: rgba(1, 0, 0, 1)"), "{}", done.text);
    let Outcome::Lowered(done) = with_kit(
        "import QtQuick\nimport Studio.Kit\nItem { Meter { } property var s: Qt.size(1, 2) }\n",
    ) else {
        panic!("kept");
    };
    assert!(
        done.text.contains("s: LjosCore.size(1, 2)"),
        "{}",
        done.text
    );
}

/// An object of the program's own type built on a view holds the delegate
/// its default property takes, whose model's roles a lowered name could
/// read: `Rows` is built on `Repeater`, so `Qt.rgba` reads `rgba` through
/// the name the file imports `Ljos.Core` under.
#[test]
fn a_native_type_built_on_a_view_holds_its_delegate() {
    let Outcome::Lowered(done) = with_kit(
        "import QtQuick\nimport Studio.Kit\nItem { Rows { model: 3; Rectangle { color: Qt.rgba(1, 0, 0, 1) } } }\n",
    ) else {
        panic!("kept");
    };
    assert!(
        done.text.contains("fill: LjosCore.rgba(1, 0, 0, 1)"),
        "{}",
        done.text
    );
}

/// Where an object's type is not known, and the file has a name of its own
/// where `Ljos.Core`'s would go, the file is kept for the type by name, so
/// that the program can describe it.
#[test]
fn a_name_an_unknown_type_could_hide_says_which_type() {
    let reason = kept_for(
        "import QtQuick\nItem { Gadget { } property color c: Qt.rgba(1, 0, 0, 1)\n function f() { var LjosCore } }\n",
    );
    assert!(
        reason.contains("`rgba`, which an object of `Gadget`, a type the pass does not know"),
        "{reason}"
    );
}

/// A file of the project beside this one whose root is a type of the
/// program's own, `Card` built on `Swatch` or `Notice` on a `Text` two of
/// its modules have.
fn natives_beside(name: &str) -> Option<Root> {
    let imports = |uris: &[&str]| uris.iter().map(ToString::to_string).collect();
    match name {
        "Card" => Some(Root {
            imports: imports(&["QtQuick", "Studio.Kit"]),
            ..root_of("Swatch", &[])
        }),
        "Notice" => Some(Root {
            imports: imports(&["Studio.Print", "Studio.Press"]),
            ..root_of("Text", &[])
        }),
        _ => None,
    }
}

/// A file built on a type of the program's own has that type's members:
/// `Swatch`'s `color` is its `Rectangle`'s, which Ljós calls `fill`, so
/// the file is kept as one that names `Swatch` itself is.
#[test]
fn a_file_built_on_a_native_type_has_its_members() {
    let Outcome::Kept(kept) = with_beside("Item { Card { color: \"red\" } }") else {
        panic!("lowered");
    };
    assert!(
        kept.to_string()
            .contains("is Rectangle's, which Ljos.Ui calls `fill"),
        "{kept}"
    );
}

/// A root named by two modules of the program's own its file imports is
/// not followed: what its `color` is is not known.
#[test]
fn a_file_built_on_a_name_two_native_modules_have_is_not_followed() {
    let Outcome::Kept(kept) = with_beside("Item { Notice { color: \"red\" } }") else {
        panic!("lowered");
    };
    assert!(
        kept.to_string()
            .contains("`color` is set on the object, whose type is not known"),
        "{kept}"
    );
}

/// `body`, importing QtQuick, beside the files of [`natives_beside`].
fn with_beside(body: &str) -> Outcome {
    lower(
        &format!("import QtQuick\n{body}\n"),
        &Styled {
            locals: &natives_beside,
            style: CONTROLS_STYLE,
            natives: Some(&Kit),
        },
    )
}

/// A program's type is built on a toolkit type, whose final members it has
/// once lowered.
#[test]
fn a_final_member_of_what_a_native_type_is_built_on_keeps_the_file() {
    let Outcome::Kept(kept) =
        with_kit("import QtQuick\nimport Studio.Kit\nItem { Swatch { property int right: 0 } }\n")
    else {
        panic!("lowered");
    };
    assert_eq!(
        kept.to_string(),
        "it declares `right`, which Ljós's `Item` has as a final member: give it another name"
    );
}

/// An item of the program's own named as Qt's `DelegateChooser` is,
/// through the name its module is imported under, is a child a positioner
/// places, not a chooser that makes nothing where it is written: what it
/// binds is read.
#[test]
fn a_program_s_own_item_named_as_a_chooser_is_placed() {
    let source = "import QtQuick\nimport Studio.Choose as X\nRow { X.DelegateChooser { width: 10; height: 10; y: 4 } }\n";
    match with_kit(source) {
        Outcome::Kept(kept) => assert!(kept.to_string().contains("`y`"), "{kept}"),
        other => panic!("{other:?}"),
    }
}
