//! Qt's positioners and line layouts lowered to `Ljos.Layout`'s one
//! arrangement (`Row`, `Column`, `Grid`), and Qt's `Flow` to Ljós's
//! (docs/DIALECT.md §4.6).
//!
//! Ljós's `Row` places a child as Qt's `Row` positioner does when the child
//! says nothing through `Layout.`, and sizes it as Qt's `RowLayout` does when
//! it does, with one size rule. A file is lowered where the two say the same
//! of every child, which the pass can only tell from what the file writes;
//! where it cannot, the file is kept and says which rule it would break.
//!
//! A `RowLayout` differs from Ljós's `Row` in what it does by default, and
//! the pass writes those defaults out: a spacing of 5, and a child centred
//! across the row. Everything else that differs keeps the file:
//!
//! - a child with a width and an implicit width: `RowLayout` takes the
//!   implicit one, Ljós's `Row` the one the file gives;
//! - a size the file gives that is not a whole number: `RowLayout` rounds
//!   the child's cell up, Ljós's `Row` does not. The pass writes the
//!   rounding out where the file binds the size through `Layout.` (a
//!   fraction it writes rounded up, anything else as `Math.ceil(…)`), which
//!   makes the child as large as its cell where Qt's leaves it the fraction
//!   smaller; a size a file's root binds, or a child's `width`, keeps it.
//!   A maximum of `Infinity`, however written, is none, and stays as it is;
//! - a layout with nothing to fill it, or only children that fill up to a
//!   maximum, that may be sized along its line: `RowLayout` spreads the
//!   room, Ljós's `Row` leaves it at the end. The file may size it, or, for
//!   the root of the file, of an inline component or of a `Component`, or an
//!   object given as a value, whatever uses or holds it may, which the file
//!   does not show;
//! - a layout in a layout that is sized, bounded or told to fill where
//!   none of its children can grow;
//! - an anchored child, and `uniformCellSizes`.
//!
//! An implicit size that may be a fraction (a `Text`'s) is rounded up by
//! both, as Ljós's box is a layout when a child has a `Layout`; the pass
//! gives a child of a `ColumnLayout` one where none says anything through
//! it. A `RowLayout`, `ColumnLayout` or `GridLayout` in a layout grows
//! along an axis where one of its children fills with no maximum, as Ljós's box does
//! when it is told to fill, and is held to its children's minimum, as
//! Ljós's is; the pass writes the fill out.
//!
//! A child of a layout that is a file of the project or an inline component
//! asks for a size as the item of Qt's its roots are built on does, and
//! what those roots bind is read as the child's.
//!
//! A positioner in a layout that is told its size there may be smaller than
//! its children in Qt's, and Ljós's box asks for the room they need; the
//! pass writes a minimum of 0 for one.
//!
//! What is written in an object of a file's type may be laid out by an
//! arrangement that file has: its root, or the one its default property is
//! an alias to (`default property alias content: below.data`). Such a child
//! is held to the rules of that arrangement, and given what they write,
//! where it is written. Where the file of the arrangement stays Qt's, only a
//! layout in it needs its fill written out. A file that stays Qt's keeps the
//! files whose arrangements it gives children written for Qt's
//! ([`crate::group()`]).
//!
//! A `GridLayout` is a `Grid` held to the same on both axes, with Qt's
//! `columnSpacing` and `rowSpacing` of 5 written out, and `spread: true`
//! where Qt's would share room no child fills over its cells. A child placed in a
//! cell of its own (`Layout.row`, `column`, `rowSpan`, `columnSpan`) is
//! placed by Ljós's `Grid` as by Qt's, one rule for both. It is kept where
//! Qt's reads it otherwise: a count across its flow (Qt's ignores it),
//! `layoutDirection`, or uniform cells.
//!
//! A `Row` positioner is lowered unless a child says something through
//! `Layout.` (Qt's ignores it, Ljós's would not), a child sets its own
//! position across the row or animates it (Qt's leaves it, Ljós's sets
//! it), a child is
//! anchored, or the file uses what only a positioner has
//! (`positioningComplete`, `Positioner`, `effectiveLayoutDirection`); its
//! `add`, `move`, `populate` and `forceLayout()` are the arrangement's. A
//! child that is a file of the project or an inline component is held to
//! the same by what its root binds.
//!
//! A `Grid` positioner is held to the same, but for a child's own position,
//! which both set on both axes. Its item alignments are Ljós's `Grid`'s,
//! which take `Align` flags: `Grid.AlignHCenter` is `Align.HCenter`, and
//! one the pass cannot read keeps the file. Its `layoutDirection` is
//! Ljós's `Grid`'s, mirrored under `LayoutMirroring` as Qt's is. It is
//! lowered unless Qt's would count room Ljós's does not: the
//! spacing after a line of children it does not fill, that of a row or
//! column it leaves empty, and a child beyond its rows and columns, which
//! Qt's leaves where it is. Where the pass cannot count the children (a
//! `Repeater`, a `visible` it cannot read, an item that may have no size)
//! it keeps the file if a count could tell the two apart. Qt's `Grid` has
//! four columns unless told; the pass writes them out, as Ljós's `Grid` is
//! one line unless told.
//!
//! Ljós's `Flow` is Qt's; a `Flow` is held to a positioner's rules so that
//! what Ljós's arrangement would read differently is not written to it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;

use ljos_edit::Change;
use ljos_syntax::ast::{LjosBinding, LjosBindingValue, LjosMember, LjosObject};
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};
use qt_types::Type;

use crate::cause::{Differs, Layout};
use crate::group::laid_out;
use crate::rules::{Content, File, FileRoot, Rule};
use crate::words::{Receiver, bound_at, code_words, member_keys, read_off, receiver};
use crate::{Cause, Kept, Ty, object_id};

/// The rule of what the pass lowers to an arrangement.
pub(crate) struct ArrangeRule;

pub(crate) const ARRANGE: ArrangeRule = ArrangeRule;

/// Each type of Qt's an arrangement is lowered from: its module, its name
/// and its shape.
const SHAPES: &[(&str, &str, Shape)] = &[
    ("QtQuick", "Row", Shape::Positioner { vertical: false }),
    ("QtQuick", "Column", Shape::Positioner { vertical: true }),
    ("QtQuick", "Grid", Shape::Grid),
    ("QtQuick", "Flow", Shape::Flow),
    (
        "QtQuick.Layouts",
        "RowLayout",
        Shape::Layout { vertical: false },
    ),
    (
        "QtQuick.Layouts",
        "ColumnLayout",
        Shape::Layout { vertical: true },
    ),
    ("QtQuick.Layouts", "GridLayout", Shape::GridLayout),
];

impl Rule for ArrangeRule {
    fn owns(&self) -> &'static [&'static str] {
        // The names of `SHAPES`, which a test holds equal.
        &[
            "Row",
            "Column",
            "Grid",
            "Flow",
            "RowLayout",
            "ColumnLayout",
            "GridLayout",
        ]
    }

    fn object(
        &self,
        object: &LjosObject<'_>,
        on: Ty,
        a_root: bool,
        file: &dyn File,
    ) -> Result<Vec<Change>, Kept> {
        // An object of a type built on one is the type's own: its file
        // says how it arranges.
        let Ty::Exact(ty) = on else {
            return Ok(Vec::new());
        };
        match Shape::of(ty) {
            Some(shape) => arrange(file.source(), object, shape, a_root, file),
            None => Ok(Vec::new()),
        }
    }
}

/// What of Qt's an object is that the pass lowers to an arrangement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    /// `Row` or `Column` of QtQuick.
    Positioner { vertical: bool },
    /// `RowLayout` or `ColumnLayout` of QtQuick.Layouts.
    Layout { vertical: bool },
    /// `Grid` of QtQuick, the positioner.
    Grid,
    /// `Flow` of QtQuick.
    Flow,
    /// `GridLayout` of QtQuick.Layouts.
    GridLayout,
}

impl Shape {
    fn of(ty: &Type) -> Option<Shape> {
        SHAPES
            .iter()
            .find(|(module, name, _)| *module == ty.module && *name == ty.name)
            .map(|(_, _, shape)| *shape)
    }

    fn vertical(self) -> bool {
        match self {
            Shape::Positioner { vertical } | Shape::Layout { vertical } => vertical,
            Shape::Grid | Shape::Flow | Shape::GridLayout => false,
        }
    }

    /// Whether Qt's places its children, as a positioner, and does not size
    /// them.
    fn positions(self) -> bool {
        !matches!(self, Shape::Layout { .. } | Shape::GridLayout)
    }

    /// What Ljós calls it.
    fn ljos(self) -> &'static str {
        match self {
            Shape::Grid | Shape::GridLayout => "Grid",
            Shape::Flow => "Flow",
            _ if self.vertical() => "Column",
            _ => "Row",
        }
    }

    fn qt(self) -> &'static str {
        match self {
            Shape::Positioner { vertical: false } => "Row",
            Shape::Positioner { vertical: true } => "Column",
            Shape::Layout { vertical: false } => "RowLayout",
            Shape::Layout { vertical: true } => "ColumnLayout",
            Shape::Grid => "Grid",
            Shape::Flow => "Flow",
            Shape::GridLayout => "GridLayout",
        }
    }
}

/// Qt's default spacing of a `RowLayout`, which Ljós's `Row` (0, as a
/// positioner's) is told.
const LAYOUT_SPACING: &str = "5";

/// Items whose implicit size is 0 unless the file gives them one, so that
/// a width the file gives is what `RowLayout` asks for too.
const ZERO_IMPLICIT: &[&str] = &["Item", "Rectangle", "MouseArea"];

/// Members only a positioner has, which Ljós's arrangement does not.
const POSITIONER_ONLY: &[&str] = &["onPositioningComplete", "positioningComplete"];

/// A positioner's transitions: Ljós's arrangement has them too, and a
/// `Flow` keeps the file for them still (see [`Layout::FlowOnly`]).
const TRANSITIONS: &[&str] = &["add", "move", "populate"];

/// Members a script reads of a positioner only, which Ljós's arrangement
/// does not have (its `forceLayout()` it has). Whose they are is the
/// receiver's, as the file's objects say (#1315): a `ListView`'s
/// `effectiveLayoutDirection` is the view's own.
const POSITIONER_ONLY_NAMES: &[&str] = &["effectiveLayoutDirection"];

/// The attached object only a positioner's children read.
const POSITIONER_ATTACHED: &str = "Positioner";

/// The edits that lower `object`, a `shape`, or why its file is kept.
fn arrange(
    source: &str,
    object: &LjosObject<'_>,
    shape: Shape,
    a_root: bool,
    types: &dyn File,
) -> Result<Vec<Change>, Kept> {
    let mut a = Arrange {
        source,
        shape,
        a_root,
        types,
        changes: Vec::new(),
        roots: RefCell::default(),
    };
    // Ljós's `Row`, `Column` and `Grid` have a `spread` of their own: one
    // the file declares would redeclare it, and `spread: true` would bind
    // the file's, so the room would not be shared.
    if shape != Shape::Flow
        && let Some(at) = declared(object, "spread")
    {
        return Err(a.keep(
            Layout::Declared {
                name: "spread".to_owned(),
                ljos: shape.ljos(),
            },
            at,
        ));
    }
    match shape {
        Shape::Positioner { .. } | Shape::Flow => a.positioner(object)?,
        Shape::Grid => {
            a.positioner(object)?;
            a.grid(object)?;
        }
        Shape::Layout { .. } | Shape::GridLayout => a.layout(object)?,
    }
    Ok(a.changes)
}

/// Children written in an object of a file's type that an arrangement of
/// that file lays out ([`content`]).
pub(crate) struct Filled {
    pub content: Content,
    /// What Ljós's arrangement calls itself.
    pub ljos: &'static str,
    /// What the children are to be written with, or why they keep the file.
    pub done: Result<Vec<Change>, Kept>,
    /// Whether Ljós's arrangement would lay the children out otherwise than
    /// Qt's as they are written: a file that is not lowered keeps the
    /// arrangement's. Never for one that stays Qt's for a reason of its own.
    pub differs: bool,
}

/// What is written in `object`, of a file's type, that an arrangement in
/// that file lays out: its children, and the objects it binds a property
/// to that is an alias to an arrangement's children.
pub(crate) fn content(object: &LjosObject<'_>, types: &dyn File) -> Vec<Filled> {
    let name = object.type_name.to_string();
    let children = object.members.iter().filter_map(|member| match member {
        LjosMember::Object(child) if !is_group(child) => Some(child),
        _ => None,
    });
    let mut slots: Vec<(Option<&str>, Vec<&LjosObject<'_>>)> = vec![(None, children.collect())];
    slots.extend(object.members.iter().filter_map(|member| {
        let LjosMember::Binding(binding) = member else {
            return None;
        };
        let given = match &binding.value {
            LjosBindingValue::Object(child) => vec![child],
            LjosBindingValue::Objects(children) => children.iter().collect(),
            LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => return None,
        };
        Some((Some(binding.name.as_simple()?), given))
    }));
    slots
        .into_iter()
        .filter(|(_, children)| !children.is_empty())
        .filter_map(|(slot, children)| {
            let content = types.content_of(&name, slot)?;
            let shape = Shape::of(content.qt)?;
            let given = |by_qt: bool| {
                let mut a = Arrange {
                    source: types.source(),
                    shape,
                    a_root: false,
                    types,
                    changes: Vec::new(),
                    roots: RefCell::default(),
                };
                a.given(object, &children, &content, by_qt)?;
                Ok(a.changes)
            };
            // Whether this file is kept, and whether it keeps the
            // arrangement's, is read of Ljós's arrangement even where that
            // file stays Qt's for another one: read of what the last settle
            // made of it, each of the two files could hold the other. Only
            // what the children are written with is Qt's then, which keeps
            // no file Ljós's does not.
            let lowered = given(content.kept_alone);
            let differs =
                !content.kept_alone && !matches!(&lowered, Ok(changes) if changes.is_empty());
            let done = match lowered {
                Ok(_) if content.kept && !content.kept_alone => given(true),
                done => done,
            };
            let done = done.map_err(|Kept { cause, at }| Kept {
                cause: match cause {
                    Cause::Layout(cause) => Layout::Content {
                        name: name.clone(),
                        qt: shape.qt(),
                        cause: Box::new(cause),
                    }
                    .into(),
                    other => other,
                },
                at,
            });
            Some(Filled {
                content,
                ljos: shape.ljos(),
                done,
                differs,
            })
        })
        .collect()
}

struct Arrange<'s, 't> {
    source: &'s str,
    shape: Shape,
    /// The root of the file or of an inline component: a file that uses
    /// it may size it.
    a_root: bool,
    types: &'t dyn File,
    changes: Vec<Change>,
    /// What [`File::file_root`] found, by the child's type: the pass asks
    /// it of a child for each name it reads.
    roots: RefCell<HashMap<String, Option<FileRoot>>>,
}

/// The anchors that place a child on each axis, by the axis: what a
/// positioner along the other axis leaves to it.
const ACROSS: [&[&str]; 2] = [
    &[
        "left",
        "right",
        "horizontalCenter",
        "leftMargin",
        "rightMargin",
        "horizontalCenterOffset",
    ],
    &[
        "top",
        "bottom",
        "verticalCenter",
        "baseline",
        "topMargin",
        "bottomMargin",
        "verticalCenterOffset",
        "baselineOffset",
    ],
];

/// The axes, as an index: width, then height.
const W: usize = 0;
const H: usize = 1;
const SIZE: [&str; 2] = ["width", "height"];
const IMPLICIT: [&str; 2] = ["implicitWidth", "implicitHeight"];
const PREFERRED: [&str; 2] = ["Layout.preferredWidth", "Layout.preferredHeight"];
const FILL: [&str; 2] = ["Layout.fillWidth", "Layout.fillHeight"];
const MINIMUM: [&str; 2] = ["Layout.minimumWidth", "Layout.minimumHeight"];
const MAXIMUM: [&str; 2] = ["Layout.maximumWidth", "Layout.maximumHeight"];
const SPAN: [&str; 2] = ["Layout.columnSpan", "Layout.rowSpan"];

impl Arrange<'_, '_> {
    fn keep(&self, cause: Layout, at: usize) -> Kept {
        Kept {
            cause: cause.into(),
            at,
        }
    }

    fn insert(&mut self, at: usize, text: impl Into<String>) {
        self.changes.push(Change {
            range: at..at,
            replacement: text.into(),
        });
    }

    fn main(&self) -> usize {
        usize::from(self.shape.vertical())
    }

    /// What the root of `child`'s file binds, for a child that is a file of
    /// the project or an inline component.
    fn file_root(&self, child: &LjosObject<'_>) -> Option<FileRoot> {
        let name = child.type_name.to_string();
        if let Some(known) = self.roots.borrow().get(&name) {
            return known.clone();
        }
        let found = match self.types.qt_type(&name) {
            Some(_) => None,
            None => self.types.file_root(&name),
        };
        self.roots.borrow_mut().insert(name, found.clone());
        found
    }

    /// What `child` says of `name`: its own binding, else its file's
    /// root's, which an object of the type has as much as one it writes.
    fn said<'o, 'a>(&self, child: &'o LjosObject<'a>, name: &str) -> Option<Said<'o, 'a>> {
        if let Some((_, b)) = bindings(child).into_iter().find(|(n, _)| n == name) {
            return Some(Said::Written(b));
        }
        let root = self.file_root(child)?;
        let value = root.said(name)?.map(str::to_owned);
        Some(Said::Root(value))
    }

    fn positioner(&mut self, object: &LjosObject<'_>) -> Result<(), Kept> {
        let qt = self.shape.qt();
        for (name, binding) in bindings(object) {
            let flow = self.shape == Shape::Flow;
            if POSITIONER_ONLY.contains(&name.as_str())
                || (flow && TRANSITIONS.contains(&name.as_str()))
            {
                // Ljós's `Flow` is Qt's, and has them.
                let why = if flow {
                    Layout::FlowOnly { name }
                } else {
                    Layout::PositionerOnly { name, qt }
                };
                return Err(self.keep(why, binding.span.start as usize));
            }
        }
        if let Some((name, at)) = Objects::of(self.source).reads_of(object, self.types) {
            return Err(self.keep(
                Layout::PositionersUse {
                    name: name.to_owned(),
                },
                at,
            ));
        }
        for child in self.laid_out(object)? {
            self.place(child)?;
        }
        Ok(())
    }

    /// One child of a positioner.
    fn place(&self, child: &LjosObject<'_>) -> Result<(), Kept> {
        for (name, binding) in bindings(child) {
            self.placed(&name, None, binding.span.start as usize)?;
        }
        // `NumberAnimation on x` gives the child its place as a binding
        // does, and a `Behavior` is there for what gives it one.
        for (name, at) in animated(child) {
            self.placed(&name, None, at)?;
        }
        // What a file's root binds places it as much as what the child
        // binds; Qt's positioner ignores both alike.
        let ty = child.type_name.to_string();
        if let Some(root) = self.file_root(child) {
            let at = child.type_name.span.start as usize;
            let bound = root.bindings.iter().map(|(name, _)| name);
            for name in bound.chain(&root.animated) {
                self.placed(name, Some(&ty), at)?;
            }
        }
        Ok(())
    }

    /// `children`, written in `object`, which the arrangement of `content`
    /// lays out in another file or an inline component: Qt's where `by_qt`,
    /// else the one Qt's is lowered to.
    fn given<'a>(
        &mut self,
        object: &LjosObject<'a>,
        children: &[&LjosObject<'a>],
        content: &Content,
        by_qt: bool,
    ) -> Result<(), Kept> {
        let mut laid = Vec::new();
        for child in children {
            match self.lay(object, child, &mut laid) {
                // Qt's layout reads a child of Qt's as it did, but a file
                // it lays out may be lowered.
                Err(why) if by_qt && laid_out(&why.cause).is_none() => {}
                done => done?,
            }
        }
        if by_qt {
            // A layout in Qt's layout grows where a child of its own fills;
            // the box it is lowered to, where it is told to.
            if !self.shape.positions() {
                for child in laid {
                    self.nested(child)?;
                }
            }
            return Ok(());
        }
        if content.counted
            && let Some(child) = laid.first()
        {
            return Err(self.keep(
                Layout::GridShown {
                    why: "its other children are not in this file".into(),
                },
                child.type_name.span.start as usize,
            ));
        }
        for child in laid {
            if self.shape.positions() {
                self.place(child)?;
            } else {
                self.child(child)?;
            }
        }
        Ok(())
    }

    /// Whether files that use this one give `object` children, through an
    /// alias of the file's.
    fn is_given(&self, object: &LjosObject<'_>) -> bool {
        object_id(object).is_some_and(|id| self.types.is_given(id))
    }

    /// Why a positioner's child binding `name` keeps the file, if it does;
    /// `root` is the type whose root binds it, when the child does not.
    fn placed(&self, name: &str, root: Option<&str>, at: usize) -> Result<(), Kept> {
        let qt = self.shape.qt();
        let cross = ["x", "y"][1 - self.main()];
        let root = root.map(str::to_owned);
        if name.starts_with("Layout.") {
            let name = name.to_owned();
            return Err(self.keep(Layout::Ignored { name, root, qt }, at));
        }
        if let Some(anchor) = name.strip_prefix("anchors.") {
            // Qt's positioner places a child along it alone: an anchor across
            // it holds there, where Ljós's places the child by its
            // alignment, which rounds a centre where Qt's anchor does not.
            if matches!(self.shape, Shape::Positioner { .. })
                && ACROSS[1 - self.main()].contains(&anchor)
            {
                let (qt, ljos) = (self.shape.qt(), self.shape.ljos());
                let name = name.to_owned();
                return Err(self.keep(Layout::AnchoredAcross { name, qt, ljos }, at));
            }
            return Err(self.anchored(name, at));
        }
        if matches!(self.shape, Shape::Positioner { .. }) && name == cross {
            let name = cross.to_owned();
            return Err(self.keep(Layout::Crossed { name, root, qt }, at));
        }
        Ok(())
    }

    /// A `Grid` positioner, past what every positioner is held to.
    fn grid(&mut self, object: &LjosObject<'_>) -> Result<(), Kept> {
        let own = bindings(object);
        let find = |n: &str| own.iter().find(|(m, _)| m == n).map(|(_, b)| *b);
        for (name, axis) in [
            (
                "horizontalItemAlignment",
                ["AlignLeft", "AlignRight", "AlignHCenter"],
            ),
            (
                "verticalItemAlignment",
                ["AlignTop", "AlignBottom", "AlignVCenter"],
            ),
        ] {
            if let Some(b) = find(name) {
                self.item_alignment(name, b, axis)?;
            }
        }
        let at = object.type_name.span.start as usize;
        let count = |name: &str| -> Result<Option<usize>, Kept> {
            let Some(b) = find(name) else {
                return Ok(None);
            };
            match number(&b.value) {
                Some(n) if n >= 0.0 && n.fract() == 0.0 => Ok(Some(n as usize).filter(|n| *n > 0)),
                _ => Err(self.keep(
                    Layout::GridCount {
                        name: name.to_owned(),
                    },
                    b.span.start as usize,
                )),
            }
        };
        let (rows, columns) = (count("rows")?, count("columns")?);
        let top_to_bottom = self.top_to_bottom(&own)?;
        // A gap the pass cannot read is one that may not be 0.
        let gap = |name: &str| match find(name).or_else(|| find("spacing")) {
            None => Some(0.0),
            Some(b) => number(&b.value),
        };
        let gaps = [gap("columnSpacing"), gap("rowSpacing")];
        let (along, across) = if top_to_bottom { (1, 0) } else { (0, 1) };
        let spaced = |axis: usize| gaps[axis] != Some(0.0);
        let shown = if self.is_given(object) {
            Shown::Unknown("files that use this one give it children".into())
        } else {
            self.shown(object)
        };
        // How Qt's `Grid` counts its cells for `n` children: along its
        // flow, then across.
        let given = if top_to_bottom {
            (rows, columns)
        } else {
            (columns, rows)
        };
        let differs = |n: usize| -> Option<Differs> {
            let (line, lines) = match given {
                (Some(l), ls) => (l, ls),
                (None, Some(ls)) => (n.div_ceil(ls).max(1), Some(ls)),
                (None, None) if top_to_bottom => (n.div_ceil(4).max(1), Some(4)),
                (None, None) => (4, None),
            };
            let placed = match (given, lines) {
                ((Some(l), Some(ls)), _) => n.min(l * ls),
                _ => n,
            };
            let a = if top_to_bottom { "column" } else { "row" };
            if matches!(given, (Some(_), Some(_))) && placed < n {
                return Some(Differs::Beyond);
            }
            if spaced(along) && n > 0 && n < line {
                return Some(Differs::SpacingAfter { line: a });
            }
            if let Some(ls) = lines
                && spaced(across)
                && placed.div_ceil(line) < ls
            {
                return Some(Differs::EmptyLine {
                    line: a,
                    lines: ls,
                    children: placed,
                    per_line: line,
                });
            }
            None
        };
        match shown {
            Shown::Between(least, most) => {
                for n in least..=most {
                    if let Some(differs) = differs(n) {
                        let for_some = least != most;
                        return Err(self.keep(Layout::Grid { differs, for_some }, at));
                    }
                }
            }
            Shown::Unknown(why) => {
                if spaced(along) || spaced(across) || matches!(given, (Some(_), Some(_))) {
                    return Err(self.keep(Layout::GridShown { why }, at));
                }
            }
        }
        // Qt's `Grid` has four columns unless told, and a count of 0 tells
        // it nothing (qml6); Ljós's is one line.
        if rows.is_none() && columns.is_none() {
            if let Some(b) = find("columns")
                && let LjosBindingValue::Expression(Expression::NumericLiteral(zero)) = &b.value
            {
                self.changes.push(Change {
                    range: zero.span.start as usize..zero.span.end as usize,
                    replacement: "4".into(),
                });
            } else if let Some(at) = after_brace(self.source, object) {
                self.insert(at, " columns: 4;");
            }
        }
        Ok(())
    }

    /// A `Grid`'s `name`, one of the flags of its `axis` as `Grid`'s or
    /// `Qt`'s member, made Ljós's `Grid`'s: `Grid.AlignHCenter` is
    /// `Align.HCenter`, and `Qt.AlignHCenter` is left to the pass that
    /// lowers `Qt`'s members.
    fn item_alignment(
        &mut self,
        name: &str,
        b: &LjosBinding<'_>,
        axis: [&str; 3],
    ) -> Result<(), Kept> {
        let unread = |kept: &Self| {
            kept.keep(
                Layout::GridUnread {
                    name: name.to_owned(),
                },
                b.span.start as usize,
            )
        };
        let LjosBindingValue::Expression(e) = &b.value else {
            return Err(unread(self));
        };
        let mut e: &Expression<'_> = e;
        while let Expression::ParenthesizedExpression(p) = e {
            e = &p.expression;
        }
        let Expression::StaticMemberExpression(m) = e else {
            return Err(unread(self));
        };
        let Expression::Identifier(id) = &m.object else {
            return Err(unread(self));
        };
        let flag = m.property.name.as_str();
        if !axis.contains(&flag) || !(id.name == "Grid" || id.name == "Qt") {
            return Err(unread(self));
        }
        if id.name == "Grid" {
            self.changes.push(Change {
                range: m.span.start as usize..m.span.end as usize,
                replacement: format!("Align.{}", &flag["Align".len()..]),
            });
        }
        Ok(())
    }

    /// Whether a `Grid` or `GridLayout` lays its children out column after
    /// column, as far as the pass can read its `flow`.
    fn top_to_bottom(&self, own: &[(String, &LjosBinding<'_>)]) -> Result<bool, Kept> {
        let Some((_, b)) = own.iter().find(|(n, _)| n == "flow") else {
            return Ok(false);
        };
        let qt = self.shape.qt();
        match &b.value {
            LjosBindingValue::Expression(Expression::StaticMemberExpression(m)) if matches!(&m.object, Expression::Identifier(id) if id.name == qt) => {
                match m.property.name.as_str() {
                    "LeftToRight" => Ok(false),
                    "TopToBottom" => Ok(true),
                    _ => Err(self.unread("flow", b)),
                }
            }
            _ => Err(self.unread("flow", b)),
        }
    }

    fn unread(&self, name: &str, b: &LjosBinding<'_>) -> Kept {
        self.keep(
            Layout::GridUnread {
                name: name.to_owned(),
            },
            b.span.start as usize,
        )
    }

    /// How many of `object`'s children a positioner places: one with no
    /// size or not visible it leaves out.
    fn shown(&self, object: &LjosObject<'_>) -> Shown {
        let (mut least, mut most) = (0, 0);
        for member in &object.members {
            let LjosMember::Object(child) = member else {
                continue;
            };
            if is_group(child) {
                continue;
            }
            let name = child.type_name.to_string();
            let ty = self.types.qt_type(&name);
            if ty.is_some_and(|t| t.name == "Repeater") {
                return Shown::Unknown("it has a `Repeater`".into());
            }
            if ty.is_some_and(|t| !is_item(t)) {
                continue;
            }
            // The program's own type that is no item shows nothing either.
            if ty.is_none()
                && self
                    .types
                    .native(&name)
                    .and_then(|native| native.base)
                    .is_some_and(|base| !is_item(base))
            {
                continue;
            }
            let own = bindings(child);
            let value = |n: &str| own.iter().find(|(m, _)| m == n).map(|(_, b)| &b.value);
            let mut maybe = match value("visible") {
                None => false,
                Some(v) => match boolean(v) {
                    Some(true) => false,
                    Some(false) => continue,
                    None => true,
                },
            };
            let size = |axis: usize| value(SIZE[axis]).or_else(|| value(IMPLICIT[axis]));
            if [W, H]
                .iter()
                .any(|a| size(*a).and_then(number) == Some(0.0))
            {
                continue;
            }
            // An item with no size of its own unless given one; a file of the
            // project may be such an item.
            let sizeless = ty.is_none_or(|t| ZERO_IMPLICIT.contains(&t.name));
            if sizeless
                && ![W, H]
                    .iter()
                    .all(|a| size(*a).and_then(number).is_some_and(|n| n > 0.0))
            {
                maybe = true;
            }
            most += 1;
            if !maybe {
                least += 1;
            }
        }
        Shown::Between(least, most)
    }

    fn anchored(&self, name: &str, at: usize) -> Kept {
        self.keep(
            Layout::Anchored {
                name: name.to_owned(),
                qt: self.shape.qt(),
                ljos: self.shape.ljos(),
            },
            at,
        )
    }

    fn layout(&mut self, object: &LjosObject<'_>) -> Result<(), Kept> {
        let ljos = self.shape.ljos();
        let main = self.main();
        let own = bindings(object);
        let uniform = [
            "uniformCellSizes",
            "uniformCellWidths",
            "uniformCellHeights",
        ];
        if let Some((n, b)) = own.iter().find(|(n, _)| uniform.contains(&n.as_str())) {
            return Err(self.keep(
                Layout::NotYet {
                    name: n.clone(),
                    ljos,
                },
                b.span.start as usize,
            ));
        }
        let grid = self.shape == Shape::GridLayout;
        if grid {
            self.grid_layout(&own)?;
        }
        let children = self.laid_out(object)?;
        for child in &children {
            self.child(child)?;
        }
        // A grid has room to spread on both axes, a line along its own.
        let axes = if grid { vec![W, H] } else { vec![main] };
        let mut spreads = false;
        for axis in axes {
            spreads |= self.spread(object, &own, &children, axis)?;
        }
        let span = object.type_name.span;
        self.changes.push(Change {
            range: span.start as usize..span.end as usize,
            replacement: ljos.to_string(),
        });
        let has = |n: &str| own.iter().any(|(m, _)| m == n);
        let defaults = if grid {
            let spacing = ["columnSpacing", "rowSpacing"]
                .into_iter()
                .filter(|n| !has(n))
                .map(|n| format!(" {n}: {LAYOUT_SPACING};"));
            spacing
                .chain(spreads.then(|| " spread: true;".to_owned()))
                .collect::<String>()
        } else if has("spacing") {
            String::new()
        } else {
            format!(" spacing: {LAYOUT_SPACING};")
        };
        if !defaults.is_empty()
            && let Some(at) = after_brace(self.source, object)
        {
            self.insert(at, defaults);
        }
        Ok(())
    }

    /// What a `GridLayout` says that Ljós's `Grid` would read otherwise.
    fn grid_layout(&self, own: &[(String, &LjosBinding<'_>)]) -> Result<(), Kept> {
        let find = |n: &str| own.iter().find(|(m, _)| m == n).map(|(_, b)| *b);
        if let Some(b) = find("layoutDirection") {
            return Err(self.keep(
                Layout::NotYet {
                    name: "layoutDirection".to_owned(),
                    ljos: "Grid",
                },
                b.span.start as usize,
            ));
        }
        // Qt's reads only the count along its flow; Ljós's reads both.
        let ignored = if self.top_to_bottom(own)? {
            ("columns", "top-to-bottom")
        } else {
            ("rows", "left-to-right")
        };
        if let Some(b) = find(ignored.0) {
            return Err(self.keep(
                Layout::GridLayoutIgnored {
                    name: ignored.0,
                    flow: ignored.1,
                },
                b.span.start as usize,
            ));
        }
        Ok(())
    }

    /// Whether Qt's layout may spread room along `axis` that no child
    /// fills, which Ljós's leaves at the end unless told to `spread` it. A
    /// child that fills up to a maximum leaves the room past it. A
    /// `GridLayout` is lowered with `spread: true`, which shares the room
    /// as Qt's does; a line layout keeps the file, as a `Column` would
    /// leave a child at the top of its widened cell where Qt's centres it.
    fn spread(
        &self,
        object: &LjosObject<'_>,
        own: &[(String, &LjosBinding<'_>)],
        children: &[&LjosObject<'_>],
        axis: usize,
    ) -> Result<bool, Kept> {
        let (qt, ljos) = (self.shape.qt(), self.shape.ljos());
        let mut fills = Some(false);
        let maybe_none = self.maybe_none(object);
        for child in children {
            // A hidden child takes no room, and fills none; one shown and
            // hidden as the file runs, or a delegate of a model that may
            // have no entry, fills only some of the time.
            let shown = self.said(child, "visible").map(|s| s.boolean());
            if shown == Some(Some(false)) {
                continue;
            }
            let some = !maybe_none.iter().any(|d| std::ptr::eq(*d, *child));
            let name = child.type_name.to_string();
            let mut told = match self.nested_layout(&name) {
                Some(line) => Some(Some(self.nested_fills(child, line, axis)?)),
                None => self.said(child, FILL[axis]).map(|s| s.boolean()),
            };
            let some = some && !self.bounded(child, axis);
            if told == Some(Some(true)) && (shown == Some(None) || !some) {
                told = Some(None);
            }
            // One that always fills takes the room, whatever one that
            // fills only some of the time does.
            match told {
                Some(Some(true)) => fills = Some(true),
                Some(None) if fills != Some(true) => fills = None,
                _ => {}
            }
        }
        if fills != Some(true) && (sized(own, axis) || self.a_root) {
            if self.shape == Shape::GridLayout {
                return Ok(true);
            }
            // A root is sized by whatever uses it, which this file does not
            // show.
            return Err(self.keep(
                Layout::Spreads {
                    qt,
                    ljos,
                    root: !sized(own, axis),
                    fill: FILL[axis],
                    maximum: MAXIMUM[axis],
                },
                object.type_name.span.start as usize,
            ));
        }
        Ok(false)
    }

    /// One child of a `RowLayout`, `ColumnLayout` or `GridLayout`.
    fn child(&mut self, child: &LjosObject<'_>) -> Result<(), Kept> {
        let (qt, ljos) = (self.shape.qt(), self.shape.ljos());
        let name = child.type_name.to_string();
        let at = child.type_name.span.start as usize;
        let own = bindings(child);
        let root = self.file_root(child);
        // What the child and its file's root bind, with where the file says
        // it: a root's binding is the child's, at its type's name.
        let mut said: Vec<(&str, usize)> = own
            .iter()
            .map(|(n, b)| (n.as_str(), b.span.start as usize))
            .collect();
        if let Some(root) = &root {
            said.extend(root.bindings.iter().map(|(n, _)| (n.as_str(), at)));
        }
        if let Some((n, at)) = said.iter().find(|(n, _)| n.starts_with("anchors.")) {
            return Err(self.anchored(n, *at));
        }
        let says_layout = said.iter().any(|(n, _)| n.starts_with("Layout."));
        // Whether Ljós's box may leave the child out, or keep a size from its
        // content as it is: one whose children have no `Layout` does both.
        let mut needs_layout = false;
        if self.nested_layout(&name).is_some() {
            self.nested(child)?;
        } else if self
            .types
            .qt_type(&name)
            .is_some_and(|t| t.module == "QtQuick.Layouts" && t.name != "Layout")
        {
            // A `StackLayout` fills its cell and is bounded by its children
            // otherwise.
            return Err(self.keep(Layout::Fills { name, qt, ljos }, at));
        } else {
            // A file's root is the item of Qt's its roots end at.
            let zero = match &root {
                Some(root) => root
                    .qt
                    .is_some_and(|t| t.module == "QtQuick" && ZERO_IMPLICIT.contains(&t.name)),
                None => {
                    ZERO_IMPLICIT.contains(&name.as_str()) && self.types.qt_type(&name).is_some()
                }
            };
            for axis in [W, H] {
                match self.request(child, &name, zero, axis)? {
                    Ask::Size(size) => needs_layout |= size == 0.0,
                    Ask::Content => needs_layout = true,
                    Ask::Given => {}
                }
            }
        }
        if !self.shape.vertical() {
            // Qt's `RowLayout` and `GridLayout` centre a child across its row
            // unless it says otherwise; Ljós's `Row` and `Grid` put it at the
            // top.
            match self.said(child, "Layout.alignment") {
                Some(Said::Written(binding)) => self.centre(binding)?,
                // The root's file says it, where this one cannot add to it.
                Some(Said::Root(_)) => {
                    return Err(self.keep(Layout::AlignmentUnread { qt, ljos }, at));
                }
                None => {
                    if let Some(at) = after_brace(self.source, child) {
                        self.insert(at, " Layout.alignment: Align.VCenter;");
                    }
                }
            }
        } else if needs_layout
            && !says_layout
            && let Some(at) = after_brace(self.source, child)
        {
            // Qt's layout counts an empty child and rounds a size from its
            // content up; Ljós's box does both once a child has a `Layout`.
            self.insert(at, " Layout.fillWidth: false;");
        }
        self.unheld(child, &name, root.as_ref());
        Ok(())
    }

    /// Tells `child`, where it is a layout, to fill its cell on each axis
    /// Qt's grows it along for a child of its own that fills.
    fn nested(&mut self, child: &LjosObject<'_>) -> Result<(), Kept> {
        let Some(shape) = self.nested_layout(&child.type_name.to_string()) else {
            return Ok(());
        };
        for axis in [W, H] {
            if self.nested_fills(child, shape, axis)?
                && bound(child, FILL[axis]).is_none()
                && let Some(at) = after_brace(self.source, child)
            {
                self.insert(at, format!(" {}: true;", FILL[axis]));
            }
        }
        Ok(())
    }

    /// Lets a positioner told its size by the layout be smaller than its
    /// children: Qt's asks for no least size, and Ljós's box for the one
    /// its children need.
    fn unheld(&mut self, child: &LjosObject<'_>, name: &str, root: Option<&FileRoot>) {
        let qt = self.types.qt_type(name).or_else(|| root?.qt);
        if !matches!(
            qt.and_then(Shape::of),
            Some(Shape::Positioner { .. } | Shape::Grid)
        ) {
            return;
        }
        for axis in [W, H] {
            let told = self
                .said(child, FILL[axis])
                .is_some_and(|s| s.boolean() != Some(false))
                || self.said(child, PREFERRED[axis]).is_some()
                || self.said(child, MAXIMUM[axis]).is_some();
            if told
                && self.said(child, MINIMUM[axis]).is_none()
                && let Some(at) = after_brace(self.source, child)
            {
                self.insert(at, format!(" {}: 0;", MINIMUM[axis]));
            }
        }
    }

    /// Whether `name` is a `RowLayout`, `ColumnLayout` or `GridLayout`, and
    /// which: a layout that, in a layout, grows as [`Self::nested_fills`]
    /// says.
    fn nested_layout(&self, name: &str) -> Option<Shape> {
        let t = self.types.qt_type(name)?;
        if t.module != "QtQuick.Layouts" {
            return None;
        }
        match t.name {
            "RowLayout" => Some(Shape::Layout { vertical: false }),
            "ColumnLayout" => Some(Shape::Layout { vertical: true }),
            "GridLayout" => Some(Shape::GridLayout),
            _ => None,
        }
    }

    /// Whether `child` is told a largest size along `axis` that may be
    /// less than the room there is.
    fn bounded(&self, child: &LjosObject<'_>, axis: usize) -> bool {
        match self.said(child, MAXIMUM[axis]) {
            Some(said) => !said.infinite(),
            None => false,
        }
    }

    /// Whether `child` may cover more than one column (`W`) or row (`H`) of
    /// the grid it is in.
    fn spans(&self, child: &LjosObject<'_>, axis: usize) -> bool {
        self.said(child, SPAN[axis])
            .is_some_and(|span| span.number() != Some(1.0))
    }

    /// Whether a `RowLayout`, `ColumnLayout` or `GridLayout` (`shape`) in a
    /// layout grows along `axis` in Qt's: where one of its children fills
    /// with no maximum, whichever cell it is in (qml6: a `GridLayout` told
    /// to fill a `RowLayout` 200 wide takes all 200 where one child of it
    /// fills), and whatever maximum another that fills stops at. Keeps the
    /// file where Ljós's box would read it otherwise: one sized or bounded
    /// by the file, one whose children fill only up to a maximum, or told
    /// to fill where none of its children can grow.
    fn nested_fills(
        &self,
        nested: &LjosObject<'_>,
        shape: Shape,
        axis: usize,
    ) -> Result<bool, Kept> {
        let (qt, ljos) = (self.shape.qt(), self.shape.ljos());
        let name = nested.type_name.to_string();
        let fills = |kept: &Self| {
            kept.keep(
                Layout::Fills {
                    name: name.clone(),
                    qt,
                    ljos,
                },
                nested.type_name.span.start as usize,
            )
        };
        let own = bindings(nested);
        let sizes = [
            SIZE[axis],
            IMPLICIT[axis],
            PREFERRED[axis],
            MINIMUM[axis],
            MAXIMUM[axis],
        ];
        if own
            .iter()
            .any(|(n, _)| sizes.contains(&n.as_str()) || n.starts_with("anchors."))
        {
            return Err(fills(self));
        }
        let inner = Arrange {
            source: self.source,
            shape,
            a_root: false,
            types: self.types,
            changes: Vec::new(),
            roots: RefCell::default(),
        };
        // One child that always grows it outweighs one that grows it only
        // some of the time.
        let (mut grows, mut maybe) = (false, false);
        let maybe_none = inner.maybe_none(nested);
        let children = inner.laid_out(nested)?;
        // A child over several columns grows only those no other child is
        // in alone, and which it is in the pass does not work out.
        let alone = shape == Shape::GridLayout
            && children.iter().any(|child| {
                inner.said(child, "visible").map(|s| s.boolean()) != Some(Some(false))
                    && inner
                        .said(child, SPAN[axis])
                        .and_then(|s| s.number())
                        .unwrap_or(1.0)
                        == 1.0
            });
        for child in children {
            // A hidden child takes no room in Qt's layout or in Ljós's box,
            // so it grows neither; one shown and hidden as the file runs
            // grows it only while shown, which no binding says.
            let shown = inner.said(child, "visible").map(|s| s.boolean());
            if shown == Some(Some(false)) {
                continue;
            }
            // A delegate grows it only while its model has an entry.
            let some = !maybe_none.iter().any(|d| std::ptr::eq(*d, child));
            let child_name = child.type_name.to_string();
            let can = match inner.nested_layout(&child_name) {
                Some(line) => inner.nested_fills(child, line, axis)?,
                None => match inner.said(child, FILL[axis]).map(|s| s.boolean()) {
                    Some(Some(true)) if !inner.bounded(child, axis) => true,
                    // Alone, one that fills up to a maximum lets Qt's
                    // layout grow only that far, which a Ljós box that
                    // fills does not stop at.
                    Some(Some(true) | None) => {
                        maybe = true;
                        false
                    }
                    _ => false,
                },
            };
            let sure = shown != Some(None) && some && !(alone && inner.spans(child, axis));
            if can && !sure {
                maybe = true;
                continue;
            }
            grows |= can;
        }
        if maybe && !grows {
            return Err(fills(self));
        }
        let told = bound(nested, FILL[axis]).map(boolean);
        // What fills it may be in the files that give it children.
        if !grows && told != Some(Some(false)) && self.is_given(nested) {
            return Err(self.keep(
                Layout::Given {
                    name,
                    qt,
                    fill: FILL[axis],
                },
                nested.type_name.span.start as usize,
            ));
        }
        match told {
            Some(Some(true)) if !grows => Err(fills(self)),
            Some(Some(told)) => Ok(told && grows),
            Some(None) => Err(fills(self)),
            None => Ok(grows),
        }
    }

    /// The size `child` asks for along `axis`, or why the file is kept.
    fn request(
        &mut self,
        child: &LjosObject<'_>,
        name: &str,
        zero: bool,
        axis: usize,
    ) -> Result<Ask, Kept> {
        let qt = self.shape.qt();
        let ljos = self.shape.ljos();
        let at = child.type_name.span.start as usize;
        for bound in [MINIMUM[axis], MAXIMUM[axis]] {
            if let Some(b) = self.said(child, bound) {
                self.rounded(&b, bound, at)?;
            }
        }
        if let Some(b) = self.said(child, PREFERRED[axis]) {
            return self.rounded(&b, PREFERRED[axis], at).map(|()| Ask::Given);
        }
        let find = |n: &str| self.said(child, n);
        let implicit = find(IMPLICIT[axis]);
        if let Some(b) = find(SIZE[axis]) {
            let zero_implicit = match &implicit {
                Some(i) => i.number() == Some(0.0),
                None => zero,
            };
            if !zero_implicit {
                return Err(self.keep(
                    Layout::NotSize {
                        name: name.to_owned(),
                        qt,
                        ljos,
                        size: SIZE[axis],
                        preferred: PREFERRED[axis],
                    },
                    b.at(at),
                ));
            }
            // The child's own size, which Qt's layout reads as it is and
            // the pass cannot round without changing the child.
            return match b.number() {
                Some(n) if n >= 0.0 && n.fract() == 0.0 => Ok(Ask::Size(n)),
                _ => Err(self.keep(
                    Layout::NotWhole {
                        what: SIZE[axis].to_owned(),
                        qt,
                        ljos,
                    },
                    b.at(at),
                )),
            };
        }
        // Both round a size from the content up.
        Ok(match implicit.as_ref().and_then(Said::number) {
            Some(n) if n.fract() == 0.0 => Ask::Size(n),
            Some(_) => Ask::Content,
            None if implicit.is_none() && zero => Ask::Size(0.0),
            None => Ask::Content,
        })
    }

    /// A size a child binds through `Layout.` (`what`), with the rounding up
    /// Qt's layout gives the child's cell written out where it is not a
    /// whole number: a fraction written rounded up, anything else the file
    /// writes as `Math.ceil(…)` (qml6: a `ColumnLayout`'s child with a
    /// `Layout.preferredHeight` of 20.3 has a cell 21 high, on both axes).
    /// Qt's leaves the child itself the fraction, which Ljós's box, sizing
    /// a child to its cell, does not. Kept where the file cannot write it:
    /// a size a file's root binds, a negative one (Qt's unset), or one that
    /// is no expression. One that is infinite has nothing to round.
    fn rounded(&mut self, said: &Said<'_, '_>, what: &str, child: usize) -> Result<(), Kept> {
        if said.infinite() {
            return Ok(());
        }
        if said.number().is_some_and(|n| n >= 0.0 && n.fract() == 0.0) {
            return Ok(());
        }
        let not_whole = |kept: &Self| {
            kept.keep(
                Layout::NotWhole {
                    what: what.to_owned(),
                    qt: kept.shape.qt(),
                    ljos: kept.shape.ljos(),
                },
                said.at(child),
            )
        };
        let Said::Written(binding) = said else {
            return Err(not_whole(self));
        };
        let LjosBindingValue::Expression(e) = &binding.value else {
            return Err(not_whole(self));
        };
        let span = e.span();
        match said.number() {
            Some(n) if n > 0.0 => self.changes.push(Change {
                range: span.start as usize..span.end as usize,
                replacement: n.ceil().to_string(),
            }),
            Some(_) => return Err(not_whole(self)),
            // A negative number written is Qt's "not set", which a rounding
            // would not keep.
            None if matches!(
                e.without_parentheses(),
                Expression::UnaryExpression(u)
                    if u.operator == UnaryOperator::UnaryNegation
                        && matches!(u.argument.without_parentheses(), Expression::NumericLiteral(_))
            ) =>
            {
                return Err(not_whole(self));
            }
            None => {
                self.insert(span.start as usize, "Math.ceil(");
                self.insert(span.end as usize, ")");
            }
        }
        Ok(())
    }

    /// A `RowLayout` child's own `Layout.alignment`, made to say it is
    /// centred across the row when it says nothing of that.
    fn centre(&mut self, binding: &LjosBinding<'_>) -> Result<(), Kept> {
        let LjosBindingValue::Expression(e) = &binding.value else {
            return Err(self.keep(Layout::AlignmentNoExpression, binding.span.start as usize));
        };
        let qt = self.shape.qt();
        let ljos = self.shape.ljos();
        let span = e.span();
        let flags = flags(e)
            .filter(|_| !self.source[span.start as usize..span.end as usize].contains('\n'));
        let Some(flags) = flags else {
            return Err(self.keep(Layout::AlignmentUnread { qt, ljos }, span.start as usize));
        };
        if flags.contains(&"AlignBaseline") {
            return Err(self.keep(
                Layout::NotYet {
                    name: "Qt.AlignBaseline".to_owned(),
                    ljos,
                },
                span.start as usize,
            ));
        }
        let vertical = ["AlignTop", "AlignBottom", "AlignVCenter", "AlignCenter"];
        if !flags.iter().any(|f| vertical.contains(f)) {
            self.insert(span.end as usize, " | Align.VCenter");
        }
        Ok(())
    }

    /// The items `object` lays out: its children that are items, and for a
    /// `Repeater` among them, its delegate.
    fn laid_out<'o, 'a>(
        &self,
        object: &'o LjosObject<'a>,
    ) -> Result<Vec<&'o LjosObject<'a>>, Kept> {
        let mut out = Vec::new();
        for member in &object.members {
            match member {
                LjosMember::Object(child) if !is_group(child) => {
                    self.lay(object, child, &mut out)?;
                }
                LjosMember::Binding(binding)
                    if matches!(binding.name.as_simple(), Some("children" | "data")) =>
                {
                    return Err(self.keep(
                        Layout::ChildrenThrough {
                            qt: self.shape.qt(),
                            through: binding.name.to_string(),
                        },
                        binding.span.start as usize,
                    ));
                }
                _ => {}
            }
        }
        Ok(out)
    }

    /// Adds to `out` what `child`, written in `object`, is laid out as:
    /// itself where it is an item, its delegates for a `Repeater`.
    fn lay<'o, 'a>(
        &self,
        object: &'o LjosObject<'a>,
        child: &'o LjosObject<'a>,
        out: &mut Vec<&'o LjosObject<'a>>,
    ) -> Result<(), Kept> {
        // A chooser a `Repeater` names by its id makes nothing where it is
        // written.
        if self.is_qt(child, "DelegateChooser") {
            return Ok(());
        }
        let Some(ty) = self.types.qt_type(&child.type_name.to_string()) else {
            if self.file_child(child)? {
                out.push(child);
            }
            return Ok(());
        };
        if ty.name == "Repeater" {
            // What a `Repeater` makes is a child of the layout as one
            // written there is.
            let (delegates, _) = self.delegates(object, child)?;
            for delegate in delegates {
                let of_qt = self
                    .types
                    .qt_type(&delegate.type_name.to_string())
                    .is_some();
                if of_qt || self.file_child(delegate)? {
                    out.push(delegate);
                }
            }
        } else if is_item(ty) {
            out.push(child);
        }
        Ok(())
    }

    /// Whether `child`, of a type of the project's files, is an item the
    /// layout arranges; the file is kept when what the layout makes of it
    /// is not known.
    fn file_child(&self, child: &LjosObject<'_>) -> Result<bool, Kept> {
        let name = child.type_name.to_string();
        if let Some(ty) = self.types.as_written(&name) {
            // A type a style is built from has no style's size: Qt's table
            // says what it is, not what size it asks for.
            if !is_item(ty) {
                return Ok(false);
            }
            if self.shape.positions() {
                return Ok(true);
            }
            return Err(self.keep(
                Layout::WrittenSize {
                    name,
                    module: ty.module,
                    qt: self.shape.qt(),
                },
                child.type_name.span.start as usize,
            ));
        }
        if let Some(native) = self.types.native(&name) {
            // The program's own type is what its toolkit base is: one that
            // is no item is not laid out, as Qt's `Timer` is not, and an
            // item's size the program does not describe.
            return match native.base {
                Some(base) if !is_item(base) => Ok(false),
                _ if self.shape.positions() => Ok(true),
                _ => Err(self.keep(
                    Layout::NativeSize {
                        name,
                        module: native.module,
                        qt: self.shape.qt(),
                    },
                    child.type_name.span.start as usize,
                )),
            };
        }
        if self.shape.positions() {
            // A positioner places any item the same as Ljós's arrangement
            // does; what it is does not matter.
            return Ok(true);
        }
        // A file whose roots end at an item of Qt's asks for a size as that
        // item does, with what they bind; one that ends at a layout or a
        // `Repeater` is sized or made otherwise, and one the pass cannot
        // follow may be anything.
        match self.file_root(child).and_then(|root| root.qt) {
            Some(qt) if qt.module != "QtQuick.Layouts" && qt.name != "Repeater" => Ok(is_item(qt)),
            Some(qt) if qt.name == "Repeater" => Err(self.keep(
                Layout::FileRepeater {
                    name,
                    qt: self.shape.qt(),
                },
                child.type_name.span.start as usize,
            )),
            // A root that is a layout, or one the pass cannot follow, is
            // sized as Ljós's box reads it where the file says all a
            // layout reads of it: the size it asks for, and whether it
            // fills, each way (#1294).
            _ if self.states_its_size(child) => Ok(true),
            _ => Err(self.keep(
                Layout::FileSize {
                    name,
                    qt: self.shape.qt(),
                },
                child.type_name.span.start as usize,
            )),
        }
    }

    /// Whether `child`, or its file's root, says all a layout reads of its
    /// size: `Layout.preferredWidth` and `Layout.preferredHeight`, with
    /// `Layout.fillWidth` and `Layout.fillHeight` false. Measured with
    /// qml6: a `RowLayout` root that says so is as large as it says in a
    /// `ColumnLayout`, whatever its children are, where its own
    /// `implicitWidth` is not read (#1294).
    fn states_its_size(&self, child: &LjosObject<'_>) -> bool {
        PREFERRED
            .iter()
            .all(|name| self.said(child, name).is_some())
            && FILL
                .iter()
                .all(|name| self.said(child, name).and_then(|s| s.boolean()) == Some(false))
    }

    /// The delegates of the Repeaters among `object`'s children whose model
    /// the file does not show to have an entry: a number of at least one,
    /// or an array that holds one. Such a Repeater may make none of them,
    /// and one given a `DelegateChooser` may make none of each choice.
    fn maybe_none<'o, 'a>(&self, object: &'o LjosObject<'a>) -> Vec<&'o LjosObject<'a>> {
        object
            .members
            .iter()
            .flat_map(|member| match member {
                LjosMember::Object(child)
                    if !is_group(child)
                        && self
                            .types
                            .qt_type(&child.type_name.to_string())
                            .is_some_and(|ty| ty.name == "Repeater") =>
                {
                    let some = match bound(child, "model") {
                        Some(LjosBindingValue::Expression(Expression::ArrayExpression(a))) => {
                            !a.elements.is_empty()
                        }
                        Some(model) => number(model).is_some_and(|n| n >= 1.0),
                        None => false,
                    };
                    match self.delegates(object, child) {
                        Ok((delegates, chosen)) if chosen || !some => delegates,
                        _ => Vec::new(),
                    }
                }
                _ => Vec::new(),
            })
            .collect()
    }

    /// What `repeater`, a child of `object`, makes, and whether a row
    /// makes only one of them, or none: its delegate, or the choices of the
    /// `DelegateChooser` it is given, inline or by the id of another of
    /// `object`'s children. A row makes the first choice that matches it.
    fn delegates<'o, 'a>(
        &self,
        object: &'o LjosObject<'a>,
        repeater: &'o LjosObject<'a>,
    ) -> Result<(Vec<&'o LjosObject<'a>>, bool), Kept> {
        let kept = || {
            self.keep(
                Layout::RepeaterDelegate,
                repeater.type_name.span.start as usize,
            )
        };
        let delegate = match delegate_of(repeater).ok_or_else(kept)? {
            Delegate::Written(o) => o,
            Delegate::Id(id) => object
                .members
                .iter()
                .find_map(|member| match member {
                    LjosMember::Object(o)
                        if object_id(o) == Some(id) && self.is_qt(o, "DelegateChooser") =>
                    {
                        Some(o)
                    }
                    _ => None,
                })
                .ok_or_else(kept)?,
        };
        // What a `Repeater` given as the delegate makes is its own child, not
        // one the pass reads here.
        if self.is_qt(delegate, "Repeater") {
            return Err(kept());
        }
        if !self.is_qt(delegate, "DelegateChooser") {
            return Ok((vec![delegate], false));
        }
        let mut choices = Vec::new();
        self.choices(delegate, &mut choices).map_err(|()| kept())?;
        Ok((choices, true))
    }

    /// Puts in `choices` what each choice of `chooser` makes. A choice
    /// whose delegate is itself a `DelegateChooser` makes one of that
    /// chooser's choices, so those are read in its place. Errs where a
    /// choice, or a chooser with none, is not one the pass reads: one that
    /// makes a `Repeater` is not, since what that makes is not read here.
    fn choices<'o, 'a>(
        &self,
        chooser: &'o LjosObject<'a>,
        choices: &mut Vec<&'o LjosObject<'a>>,
    ) -> Result<(), ()> {
        let before = choices.len();
        for member in &chooser.members {
            match member {
                LjosMember::Object(choice) if !is_group(choice) => match delegate_of(choice) {
                    Some(Delegate::Written(made)) if self.is_qt(choice, "DelegateChoice") => {
                        if self.is_qt(made, "DelegateChooser") {
                            self.choices(made, choices)?;
                        } else if self.is_qt(made, "Repeater") {
                            // What a `Repeater` written as the choice makes
                            // is its own child, not one the pass reads here.
                            return Err(());
                        } else {
                            choices.push(made);
                        }
                    }
                    _ => return Err(()),
                },
                // Choices given as a list are not ones the pass reads.
                LjosMember::Binding(b) if b.name.as_simple() == Some("choices") => {
                    return Err(());
                }
                _ => {}
            }
        }
        if choices.len() == before {
            return Err(());
        }
        Ok(())
    }

    /// Whether `object` is Qt's `name` itself, as the file's imports and
    /// the project resolve the name it is written as: a type of the
    /// program's own, or a file of the project, named the same is not.
    fn is_qt(&self, object: &LjosObject<'_>, name: &str) -> bool {
        matches!(self.types.object_ty(object), Some(Ty::Exact(ty)) if ty.name == name)
    }
}

/// What a `Repeater` or a `DelegateChoice` is given to make.
enum Delegate<'o, 'a> {
    /// An object written as its child, or bound to its `delegate`.
    Written(&'o LjosObject<'a>),
    /// The id its `delegate` is bound to.
    Id(&'a str),
}

/// What `owner` is given to make, when the pass can read it: a `delegate`
/// bound to a `Component` or to an expression other than an id is not.
fn delegate_of<'o, 'a>(owner: &'o LjosObject<'a>) -> Option<Delegate<'o, 'a>> {
    let mut found = None;
    for member in &owner.members {
        match member {
            // A `Component` written as the child is read no more than one
            // bound to `delegate` is: what it makes is its own child.
            LjosMember::Object(o) if !is_group(o) => {
                if o.type_name.as_simple() == Some("Component") {
                    return None;
                }
                found = Some(Delegate::Written(o));
            }
            LjosMember::Binding(b) if b.name.as_simple() == Some("delegate") => {
                found = Some(match &b.value {
                    LjosBindingValue::Object(o) if o.type_name.as_simple() != Some("Component") => {
                        Delegate::Written(o)
                    }
                    LjosBindingValue::Expression(Expression::Identifier(id)) => {
                        Delegate::Id(id.name.as_str())
                    }
                    _ => return None,
                });
            }
            _ => {}
        }
    }
    found
}

/// What a layout's child asks for along one axis.
enum Ask {
    /// A size the file gives it, or the pass can read.
    Size(f64),
    /// One that fills or is given: Ljós's box sizes it as Qt's does.
    Given,
    /// A size from its content, which may be a fraction, or nothing.
    Content,
}

/// What a layout's child says of one name.
enum Said<'o, 'a> {
    /// A binding the child writes.
    Written(&'o LjosBinding<'a>),
    /// One the root of its file binds, with its value when that is a number,
    /// `Infinity`, or `true` or `false`.
    Root(Option<String>),
}

impl Said<'_, '_> {
    /// The number it is, when that is a finite one.
    fn number(&self) -> Option<f64> {
        match self {
            Said::Written(b) => number(&b.value),
            Said::Root(value) => value
                .as_deref()?
                .parse()
                .ok()
                .filter(|n: &f64| n.is_finite()),
        }
    }

    /// Whether it is `Infinity`, however written: as a maximum, none.
    fn infinite(&self) -> bool {
        match self {
            Said::Written(b) => infinite(&b.value),
            Said::Root(value) => value.as_deref() == Some(INFINITY),
        }
    }

    fn boolean(&self) -> Option<bool> {
        match self {
            Said::Written(b) => boolean(&b.value),
            Said::Root(value) => value.as_deref()?.parse().ok(),
        }
    }

    /// Where the file says it: a root's binding is said at `child`, the
    /// name of the child's type.
    fn at(&self, child: usize) -> usize {
        match self {
            Said::Written(b) => b.span.start as usize,
            Said::Root(_) => child,
        }
    }
}

/// How many children a positioner places, as far as the pass can tell.
enum Shown {
    Between(usize, usize),
    Unknown(String),
}

/// `anchors { }`, `font { }`: a group of the object, not a child.
pub(crate) fn is_group(object: &LjosObject<'_>) -> bool {
    object
        .type_name
        .parts
        .first()
        .is_some_and(|p| p.starts_with(|c: char| c.is_ascii_lowercase()))
}

fn is_item(ty: &'static Type) -> bool {
    let mut at = Some(ty);
    while let Some(t) = at {
        if t.name == "Item" && t.module == "QtQuick" {
            return true;
        }
        at = t.prototype();
    }
    false
}

/// Where `object` declares `name` as a property, function or signal of its
/// own.
fn declared(object: &LjosObject<'_>, name: &str) -> Option<usize> {
    object.members.iter().find_map(|member| {
        let (own, at) = match member {
            LjosMember::Property(p) => (p.name.name.as_str(), p.span.start),
            LjosMember::Function(f) => (f.id.as_ref()?.name.as_str(), f.span.start),
            LjosMember::Signal(s) => (s.name.name.as_str(), s.span.start),
            _ => return None,
        };
        (own == name).then_some(at as usize)
    })
}

/// Every binding of `object` by its dotted name, with those of its groups
/// (`anchors { left: … }` as `anchors.left`).
fn bindings<'o, 'a>(object: &'o LjosObject<'a>) -> Vec<(String, &'o LjosBinding<'a>)> {
    let mut out = Vec::new();
    for member in &object.members {
        match member {
            LjosMember::Binding(b) => out.push((b.name.to_string(), b)),
            LjosMember::Object(group) if is_group(group) => {
                for (name, b) in bindings(group) {
                    out.push((format!("{}.{name}", group.type_name), b));
                }
            }
            _ => {}
        }
    }
    out
}

/// The names `object` binds, as [`bindings`] has them.
pub(crate) fn binding_names(object: &LjosObject<'_>) -> Vec<String> {
    bindings(object).into_iter().map(|(n, _)| n).collect()
}

/// The members of `object` a value source or a `Behavior` is written `on`,
/// and where.
fn animated(object: &LjosObject<'_>) -> Vec<(String, usize)> {
    object
        .members
        .iter()
        .filter_map(|member| match member {
            LjosMember::Object(source) => {
                let on = source.on.as_ref()?;
                Some((on.to_string(), source.span.start as usize))
            }
            _ => None,
        })
        .collect()
}

/// The names of what [`animated`] finds.
pub(crate) fn animated_names(object: &LjosObject<'_>) -> Vec<String> {
    animated(object).into_iter().map(|(n, _)| n).collect()
}

/// The bindings of `object` whose value is a number, `Infinity` or a
/// boolean, by name, with that value written out: what a layout reads of how an object of a
/// type whose root `object` is asks to be sized.
pub(crate) fn literal_values(object: &LjosObject<'_>) -> Vec<(String, String)> {
    bindings(object)
        .into_iter()
        .filter_map(|(n, b)| {
            let value = number(&b.value)
                .map(|v| v.to_string())
                .or_else(|| infinite(&b.value).then(|| INFINITY.to_owned()))
                .or_else(|| boolean(&b.value).map(|v| v.to_string()))?;
            Some((n, value))
        })
        .collect()
}

fn bound<'o, 'a>(object: &'o LjosObject<'a>, name: &str) -> Option<&'o LjosBindingValue<'a>> {
    bindings(object)
        .into_iter()
        .find(|(n, _)| n == name)
        .map(|(_, b)| &b.value)
}

/// Whether the layout is given its size along `axis` by the file, so that
/// it can have room its children do not take. One told not to fill the
/// layout it is in has what they ask for.
fn sized(own: &[(String, &LjosBinding<'_>)], axis: usize) -> bool {
    let has = |n: &str| own.iter().any(|(m, _)| m == n);
    let (a, b) = if axis == W {
        ("anchors.left", "anchors.right")
    } else {
        ("anchors.top", "anchors.bottom")
    };
    let fills = own
        .iter()
        .any(|(m, b)| m == FILL[axis] && boolean(&b.value) != Some(false));
    has(SIZE[axis]) || has("anchors.fill") || (has(a) && has(b)) || fills
}

/// How [`literal_values`] writes an infinite value.
const INFINITY: &str = "Infinity";

/// Whether `value` is the maximum Qt's layouts say a child has when it is
/// told none: `Infinity` or `Number.POSITIVE_INFINITY`, or a number written
/// too large to be another (`1e999`), in parentheses or after a `+` or not.
fn infinite(value: &LjosBindingValue<'_>) -> bool {
    matches!(value, LjosBindingValue::Expression(e) if is_infinite(e))
}

fn is_infinite(e: &Expression<'_>) -> bool {
    let of_number = |object: &Expression<'_>| object.without_parentheses().is_specific_id("Number");
    match e.without_parentheses() {
        Expression::Identifier(id) => id.name == INFINITY,
        Expression::NumericLiteral(n) => n.value.is_infinite(),
        Expression::UnaryExpression(u) => {
            u.operator == UnaryOperator::UnaryPlus && is_infinite(&u.argument)
        }
        Expression::StaticMemberExpression(m) => {
            m.property.name == "POSITIVE_INFINITY" && of_number(&m.object)
        }
        Expression::ComputedMemberExpression(m) => {
            matches!(
                m.expression.without_parentheses(),
                Expression::StringLiteral(name) if name.value == "POSITIVE_INFINITY"
            ) && of_number(&m.object)
        }
        _ => false,
    }
}

/// The number `value` is written as, when that is a finite one.
fn number(value: &LjosBindingValue<'_>) -> Option<f64> {
    match value {
        LjosBindingValue::Expression(Expression::NumericLiteral(n)) => {
            Some(n.value).filter(|n| n.is_finite())
        }
        _ => None,
    }
}

fn boolean(value: &LjosBindingValue<'_>) -> Option<bool> {
    match value {
        LjosBindingValue::Expression(Expression::BooleanLiteral(b)) => Some(b.value),
        _ => None,
    }
}

/// `Qt.AlignLeft | Qt.AlignVCenter`: the flags, when that is all it is.
fn flags<'a>(e: &Expression<'a>) -> Option<Vec<&'a str>> {
    match e {
        Expression::StaticMemberExpression(m) => match &m.object {
            Expression::Identifier(id) if id.name == "Qt" => Some(vec![m.property.name.as_str()]),
            _ => None,
        },
        Expression::BinaryExpression(b) if b.operator == BinaryOperator::BitwiseOR => {
            let mut l = flags(&b.left)?;
            l.extend(flags(&b.right)?);
            Some(l)
        }
        Expression::ParenthesizedExpression(p) => flags(&p.expression),
        _ => None,
    }
}

/// Just after the `{` that opens `object`'s members.
fn after_brace(source: &str, object: &LjosObject<'_>) -> Option<usize> {
    let from = object.type_name.span.end as usize;
    let range: Range<usize> = from..object.span.end as usize;
    source.get(range)?.find('{').map(|i| from + i + 1)
}

/// What `object`'s own `parent:` binding names, where it has one: the
/// id, where it is one name alone.
fn reparented(object: &LjosObject<'_>) -> Option<Option<String>> {
    object.members.iter().find_map(|member| match member {
        LjosMember::Binding(LjosBinding { name, value, .. }) if name.to_string() == "parent" => {
            Some(match value {
                LjosBindingValue::Expression(Expression::Identifier(id)) => {
                    Some(id.name.to_string())
                }
                _ => None,
            })
        }
        _ => None,
    })
}

/// An object of the file, as [`Objects`] has it.
struct Node {
    span: Range<usize>,
    ty: String,
    id: Option<String>,
    parent: Option<usize>,
    /// The root of the component the object is in: the file's, an inline
    /// component's, or a `Component`'s or a delegate's object.
    root: usize,
    /// Its own `parent:` binding, where it has one: the id it names, if it
    /// names one alone.
    reparented: Option<Option<String>>,
}

/// Where an object is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShownIn {
    /// In this object of the file.
    In(usize),
    /// In none of the file's: it is the file's root.
    Outside,
    /// The pass does not know: its `parent:` binding says what it is not
    /// able to follow.
    Unknown,
}

/// The file's objects, in the order they are written, so that the last one
/// whose span holds an offset is the innermost there.
struct Objects<'s> {
    source: &'s str,
    nodes: Vec<Node>,
}

impl<'s> Objects<'s> {
    fn of(source: &'s str) -> Objects<'s> {
        let allocator = ljos_syntax::Allocator::default();
        let parsed = ljos_syntax::parse(&allocator, source);
        let mut objects = Objects {
            source,
            nodes: Vec::new(),
        };
        objects.walk(&parsed.document.root, None, None);
        objects
    }

    fn walk(&mut self, object: &LjosObject<'_>, parent: Option<usize>, root: Option<usize>) {
        let at = self.nodes.len();
        let ty = object.type_name.to_string();
        let root = root.unwrap_or(at);
        self.nodes.push(Node {
            span: object.span.start as usize..object.span.end as usize,
            id: object_id(object).map(str::to_owned),
            parent,
            root,
            ty,
            reparented: reparented(object),
        });
        // A `Component`'s object is made apart from the file's, as a
        // delegate's is: its unqualified names are its own scope's.
        let a_component = self.nodes[at].ty.rsplit('.').next() == Some("Component");
        let inner = |own_scope: bool| {
            if own_scope || a_component {
                None
            } else {
                Some(root)
            }
        };
        for member in &object.members {
            match member {
                LjosMember::Object(child) => self.walk(child, Some(at), inner(false)),
                LjosMember::Binding(LjosBinding { name, value, .. }) => {
                    let delegate = name.to_string() == "delegate";
                    self.walk_value(value, at, inner(delegate));
                }
                LjosMember::Property(property) => {
                    if let Some(value) = &property.value {
                        self.walk_value(value, at, inner(false));
                    }
                }
                LjosMember::InlineComponent(component) => {
                    self.walk(&component.object, Some(at), None);
                }
                _ => {}
            }
        }
    }

    fn walk_value(&mut self, value: &LjosBindingValue<'_>, parent: usize, root: Option<usize>) {
        match value {
            LjosBindingValue::Object(object) => self.walk(object, Some(parent), root),
            LjosBindingValue::Objects(objects) => {
                for object in objects {
                    self.walk(object, Some(parent), root);
                }
            }
            _ => {}
        }
    }

    /// The innermost object whose span holds `at`.
    fn at(&self, at: usize) -> Option<usize> {
        self.nodes.iter().rposition(|node| node.span.contains(&at))
    }

    /// The first place the file reads a member only Qt's positioner
    /// `object` has, of it: what it reads and where.
    fn reads_of(&self, object: &LjosObject<'_>, types: &dyn File) -> Option<(&'static str, usize)> {
        let this = self
            .nodes
            .iter()
            .position(|node| node.span.start == object.span.start as usize)?;
        let span = &self.nodes[this].span;
        let mut first: Option<(&'static str, usize)> = None;
        let mut note = |name: &'static str, at: usize| {
            if first.is_none_or(|(_, was)| at < was) {
                first = Some((name, at));
            }
        };
        let source = self.source;
        for name in POSITIONER_ONLY_NAMES {
            // `row["effectiveLayoutDirection"]` reads it as
            // `row.effectiveLayoutDirection` does.
            let mut places: Vec<usize> = code_words(source, name).collect();
            places.extend(member_keys(source, name));
            places.sort_unstable();
            for at in places {
                if self.reads_member_of(this, name, at, types) {
                    note(name, at);
                    break;
                }
            }
        }
        if let Some(at) = self.attached_read(span) {
            note(POSITIONER_ATTACHED, at);
        }
        first
    }

    /// The first `Positioner.` the positioner spanning `span` gives: a
    /// child's is its positioner's, and one in a component may be made
    /// inside it too, when the positioner names it (`delegate: cell`).
    fn attached_read(&self, span: &Range<usize>) -> Option<usize> {
        let source = self.source;
        let mut places: Vec<usize> = code_words(source, POSITIONER_ATTACHED).collect();
        places.extend(member_keys(source, POSITIONER_ATTACHED));
        places.sort_unstable();
        places.into_iter().find(|&at| {
            if !read_off(source, at) {
                return false;
            }
            match receiver(source, at) {
                Receiver::None => {
                    span.contains(&at) || self.at(at).is_some_and(|node| self.named_in(node, span))
                }
                // `cell.Positioner` is `cell`'s, wherever it is read.
                read => self.attached_of(read, at, span),
            }
        })
    }

    /// Whether `receiver.Positioner`, read at `at`, may be the attached
    /// object of a child of the positioner spanning `span`: the object the
    /// receiver names is inside it. A receiver the file does not resolve
    /// counts, so the file is kept.
    fn attached_of(&self, receiver: Receiver<'_>, at: usize, span: &Range<usize>) -> bool {
        let Some(inner) = self.at(at) else {
            return true;
        };
        let inside = |node: usize| {
            let of = &self.nodes[node].span;
            (span.contains(&of.start) && of != span) || self.named_in(node, span)
        };
        match receiver {
            Receiver::None | Receiver::Other => true,
            Receiver::Id("parent") => match self.visual_parent(inner) {
                ShownIn::In(parent) => inside(parent),
                ShownIn::Outside | ShownIn::Unknown => true,
            },
            Receiver::Id("this") => inside(inner),
            Receiver::Id(id) if binds_lexically(self.source, id) => true,
            Receiver::Id(id) => self.resolve_id(inner, id).is_none_or(inside),
        }
    }

    /// The object `id` names where `node` reads it: the one of its
    /// component that has it, else of a component around that. None
    /// where none has it, or two of one component do.
    fn resolve_id(&self, node: usize, id: &str) -> Option<usize> {
        let mut root = self.nodes[node].root;
        loop {
            let mut found = (0..self.nodes.len())
                .filter(|&n| self.nodes[n].root == root && self.nodes[n].id.as_deref() == Some(id));
            if let Some(first) = found.next() {
                return found.next().is_none().then_some(first);
            }
            if root == 0 {
                return None;
            }
            root = self.nodes[root].parent.map_or(0, |p| self.nodes[p].root);
        }
    }

    /// The object `node` is shown in: the one its own `parent:` names,
    /// else the one it is written in, and a `Repeater`'s delegate is its
    /// parent's, not the `Repeater`'s.
    fn visual_parent(&self, node: usize) -> ShownIn {
        match &self.nodes[node].reparented {
            Some(Some(id)) => {
                return self
                    .resolve_id(node, id)
                    .map_or(ShownIn::Unknown, ShownIn::In);
            }
            Some(None) => return ShownIn::Unknown,
            None => {}
        }
        let last = |n: usize| self.nodes[n].ty.rsplit('.').next().map(str::to_owned);
        let Some(mut parent) = self.nodes[node].parent else {
            return ShownIn::Outside;
        };
        // `delegate: Component { … }` puts a `Component` between them.
        if last(parent).as_deref() == Some("Component")
            && let Some(up) = self.nodes[parent].parent
            && last(up).as_deref() == Some("Repeater")
        {
            parent = up;
        }
        while last(parent).as_deref() == Some("Repeater") {
            let Some(up) = self.nodes[parent].parent else {
                return ShownIn::Outside;
            };
            parent = up;
        }
        ShownIn::In(parent)
    }

    /// Whether a component `node` is in, or one around that, is named
    /// inside `span`: by the id of its object or of its `Component`, or by
    /// its inline component's name. The file's own scope is no component.
    fn named_in(&self, node: usize, span: &Range<usize>) -> bool {
        let source = self.source;
        let mut root = self.nodes[node].root;
        while root != 0 {
            let component = &self.nodes[root];
            let wrapper = component
                .parent
                .filter(|&p| self.nodes[p].ty.rsplit('.').next() == Some("Component"));
            let inline = source[..component.span.start]
                .trim_end()
                .strip_suffix(':')
                .map(str::trim_end)
                .and_then(|before| {
                    let of_a_word = |c: char| c.is_alphanumeric() || c == '_';
                    // Past the last character not of a word, whatever its width.
                    let name_at = before
                        .char_indices()
                        .rev()
                        .find(|&(_, c)| !of_a_word(c))
                        .map_or(0, |(at, c)| at + c.len_utf8());
                    let keyword = before[..name_at]
                        .trim_end()
                        .strip_suffix("component")
                        .is_some_and(|rest| !rest.ends_with(of_a_word));
                    (keyword && name_at < before.len()).then(|| &before[name_at..])
                });
            let names = [
                component.id.as_deref(),
                wrapper.and_then(|p| self.nodes[p].id.as_deref()),
                inline,
            ];
            if names
                .into_iter()
                .flatten()
                .any(|name| code_words(source, name).any(|at| span.contains(&at)))
            {
                return true;
            }
            root = component.parent.map_or(0, |p| self.nodes[p].root);
        }
        false
    }

    /// Whether the read of `name` at `at` is of the object `this`, or may
    /// be: a receiver the file does not resolve (`a.b.effectiveLayoutDirection`, a
    /// property's or a parameter's) counts, so the file is kept.
    fn reads_member_of(&self, this: usize, name: &str, at: usize, types: &dyn File) -> bool {
        let source = self.source;
        let Some(inner) = self.at(at) else {
            return false;
        };
        let before = source[..at].trim_end();
        if before.ends_with("function") {
            // A function of the file's own by the name.
            return false;
        }
        let id = match receiver(source, at) {
            Receiver::Id(id) => id,
            Receiver::Other => return true,
            Receiver::None => {
                // Unqualified: the innermost object's member, else its
                // component root's.
                if inner == this {
                    return true;
                }
                let has = |node: usize| {
                    types
                        .qt_type(&self.nodes[node].ty)
                        .is_some_and(|ty| ty.has_method(name) || ty.property(name).is_some())
                };
                return !has(inner) && self.nodes[inner].root == this;
            }
        };
        match id {
            "parent" => match self.visual_parent(inner) {
                ShownIn::In(parent) => parent == this,
                ShownIn::Outside => false,
                ShownIn::Unknown => true,
            },
            "this" => inner == this,
            // A parameter or a local by the name of an id hides the id: what
            // it holds is not known.
            _ if binds_lexically(source, id) => true,
            _ if self.nodes[this].id.as_deref() == Some(id) => true,
            _ if types.is_id(id) || self.nodes.iter().any(|n| n.id.as_deref() == Some(id)) => false,
            _ => true,
        }
    }
}

/// Whether a script of `source` binds `name` itself: a parameter of a
/// function or an arrow, a `let`, `const` or `var`, or a `catch`'s. Where
/// it does, the name may not be the id it spells, so a read off it is not
/// known to be the id's; the scope it binds in is not looked at.
fn binds_lexically(source: &str, name: &str) -> bool {
    code_words(source, name).any(|at| bound_at(source, at))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the file's `Positioner.` is one the file's positioner of
    /// type `ty` gives.
    fn gives(source: &str, ty: &str) -> bool {
        let objects = Objects::of(source);
        let node = objects
            .nodes
            .iter()
            .find(|node| node.ty == ty)
            .expect("the positioner");
        objects.attached_read(&node.span).is_some()
    }

    /// A component's `Positioner.index` is a positioner's only when the
    /// positioner names it: by its `Component`'s id or its inline name.
    #[test]
    fn a_component_s_positioner_read_is_of_the_positioner_that_names_it() {
        let cell = "Component { id: cell; Text { text: Positioner.index } }";
        assert!(gives(
            &format!("Item {{ {cell} Column {{ Repeater {{ delegate: cell }} }} }}"),
            "Column"
        ));
        assert!(!gives(
            &format!("Item {{ {cell} Column {{ Text {{ }} }} }}"),
            "Column"
        ));
        let inline = "component Cell: Text { text: Positioner.index }";
        assert!(gives(
            &format!("Item {{ {inline}\n Column {{ Cell {{ }} }} }}"),
            "Column"
        ));
        assert!(!gives(
            &format!("Item {{ {inline}\n Column {{ MyCell {{ }} }} }}"),
            "Column"
        ));
        assert!(gives(
            "Item { Column { Text { text: Positioner.index } } }",
            "Column"
        ));
    }

    #[test]
    fn the_rule_owns_the_names_of_its_shapes() {
        let names: Vec<&str> = SHAPES.iter().map(|(_, name, _)| *name).collect();
        assert_eq!(ARRANGE.owns(), names.as_slice());
    }
}
