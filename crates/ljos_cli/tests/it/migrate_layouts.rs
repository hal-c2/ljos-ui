//! What `ljos migrate` lowers a layout to measures as the layout did: a few
//! hundred layouts, made from a fixed seed, are laid out as written and as
//! lowered, and every item must be where it was and as large (#1657, #1661).
//!
//! Each layout is a file of one project, some with a second file that lays
//! out what the first gives it, and some of those with a third that keeps
//! the second one Qt's. The whole project is one scene, which says
//! where each item is, so the test runs the program three times however
//! many layouts there are.
//!
//! The two are not laid out by the same code: Qt's layouts and the
//! arrangements of `Ljos.Layout` each have their own way to divide the room,
//! and what migrate lowers is right only while the two agree.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

/// How many layouts are made. Each is made from its own number, so one
/// that fails is the same layout whatever this is.
const LAYOUTS: u64 = 400;

const HEAD: &str = "import QtQuick\nimport QtQuick.Layouts\n";

const LAYOUT_TYPES: [&str; 3] = ["RowLayout", "ColumnLayout", "GridLayout"];
/// Each layout twice, so that layouts in layouts are common.
const TYPES: [&str; 10] = [
    "RowLayout",
    "ColumnLayout",
    "GridLayout",
    "RowLayout",
    "ColumnLayout",
    "GridLayout",
    "Row",
    "Column",
    "Grid",
    "Flow",
];

/// `SplitMix64`: the same numbers on every machine.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[usize::try_from(self.next() % of.len() as u64).expect("an index")]
    }

    fn percent(&mut self, chance: u64) -> bool {
        self.next() % 100 < chance
    }
}

/// What a layout's child says through `Layout.`: whether it fills, its
/// bounds and its place in its cell.
fn says(r: &mut Seeded, out: &mut String) {
    for axis in ["Width", "Height"] {
        match r.next() % 20 {
            0..7 => write!(out, " Layout.fill{axis}: true;").unwrap(),
            7..9 => write!(out, " Layout.fill{axis}: false;").unwrap(),
            _ => {}
        }
        if r.percent(10) {
            write!(out, " Layout.minimum{axis}: {};", r.pick(&[15, 60])).unwrap();
        }
        if r.percent(10) {
            write!(out, " Layout.maximum{axis}: {};", r.pick(&[30, 80])).unwrap();
        }
    }
    if r.percent(25) {
        let to = r.pick(&["AlignRight", "AlignBottom", "AlignCenter", "AlignTop"]);
        write!(out, " Layout.alignment: Qt.{to};").unwrap();
    }
}

/// Where an object is written: the type that holds it, and whether that one
/// has a width that is not its children's.
#[derive(Clone, Copy)]
struct Held {
    by: &'static str,
    wide: bool,
}

impl Held {
    fn in_a_layout(self) -> bool {
        LAYOUT_TYPES.contains(&self.by)
    }
}

/// An item with a size: implicit, explicit, asked for, or its parent's.
fn leaf(r: &mut Seeded, held: Held) -> String {
    let mut out = format!("{} {{", r.pick(&["Rectangle", "Item"]));
    let (w, h) = (r.pick(&[10, 20, 46, 90]), r.pick(&[10, 20, 46, 70]));
    let size = match r.pick(&["implicit", "explicit", "preferred", "parent"]) {
        "explicit" => format!(" width: {w}; height: {h};"),
        "preferred" if held.in_a_layout() => {
            format!(" Layout.preferredWidth: {w}; Layout.preferredHeight: {h};")
        }
        // As wide as what is as wide as its children would be a loop.
        "parent" if held.wide && !held.in_a_layout() => {
            format!(" width: parent.width; height: {h};")
        }
        _ => format!(" implicitWidth: {w}; implicitHeight: {h};"),
    };
    out += &size;
    if held.in_a_layout() {
        says(r, &mut out);
    }
    out + " }"
}

/// An arrangement of one to three children, `depth` deep at most, and what
/// it is to what is written in it.
fn arrangement(r: &mut Seeded, held: Held, depth: u32, id: Option<&str>) -> (String, Held) {
    let by = r.pick(&TYPES);
    let mut out = format!("{by} {{");
    if let Some(id) = id {
        write!(out, " id: {id};").unwrap();
    }
    if matches!(by, "GridLayout" | "Grid") {
        out += " columns: 2;";
    }
    let mut wide = false;
    if held.in_a_layout() {
        let before = out.len();
        says(r, &mut out);
        wide = held.wide && out[before..].contains("fillWidth: true");
    } else if r.percent(60) {
        wide = true;
        out += r.pick(&[
            " width: 70; height: 40;",
            " width: 150; height: 90;",
            " width: 120;",
        ]);
    }
    let me = Held { by, wide };
    for _ in 0..=r.next() % 3 {
        out.push(' ');
        out += &child(r, me, depth);
    }
    (out + " }", me)
}

fn child(r: &mut Seeded, held: Held, depth: u32) -> String {
    if depth > 0 && r.percent(40) {
        arrangement(r, held, depth - 1, None).0
    } else {
        leaf(r, held)
    }
}

/// How what a layout holds reaches it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Through {
    /// It is written there.
    Written,
    /// The default property of another file, an alias to a layout's
    /// children.
    Alias,
    /// Another file whose root is the layout.
    Root,
    /// The default alias of an inline component.
    Inline,
}

/// A file `migrate` keeps, that gives the layout of `field` a child written
/// for Qt's: Ljós's `Row`, `Column` and `Grid` round no size, and a
/// positioner has no `Layout`.
fn keeper(field: &str) -> String {
    format!(
        "{HEAD}Item {{\n    WorkerScript {{ }}\n    {field} {{ Rectangle {{ \
         Layout.preferredWidth: 20.3; Layout.preferredHeight: 10 }} }}\n}}\n"
    )
}

/// The files of the layout `n`: `Case7.qml`, and `Field7.qml` where another
/// file lays out what it writes, which `Keeper7.qml` may keep.
fn files(n: u64) -> (Through, Vec<(String, String)>) {
    let mut r = Seeded(n);
    let item = Held {
        by: "Item",
        wide: true,
    };
    let through = r.pick(&[
        Through::Written,
        Through::Written,
        Through::Alias,
        Through::Root,
        Through::Inline,
    ]);
    let field = format!("Field{n}");
    let case = |body: String| {
        (
            format!("Case{n}.qml"),
            format!("{HEAD}Item {{\n    width: 200; height: 150\n    {body}\n}}\n"),
        )
    };
    if through == Through::Written {
        return (through, vec![case(arrangement(&mut r, item, 2, None).0)]);
    }
    let (below, held) = arrangement(&mut r, item, 1, Some("below"));
    let given: Vec<String> = (0..=r.next() % 2).map(|_| child(&mut r, held, 1)).collect();
    let given = given.join(" ");
    let aliased = format!(
        "Item {{ width: 150; height: 90; default property alias content: below.data; {below} }}"
    );
    let mut files = match through {
        Through::Inline => vec![case(format!(
            "component Within: {aliased}\n    Within {{ {given} }}"
        ))],
        Through::Alias => vec![
            case(format!("{field} {{ {given} }}")),
            (format!("{field}.qml"), format!("{HEAD}{aliased}\n")),
        ],
        Through::Root | Through::Written => vec![
            case(format!("{field} {{ {given} }}")),
            (format!("{field}.qml"), format!("{HEAD}{below}\n")),
        ],
    };
    if through != Through::Inline && r.percent(35) {
        files.push((format!("Keeper{n}.qml"), keeper(&field)));
    }
    (through, files)
}

/// The scene that holds every layout, and says where each of their items is
/// once they are laid out: `7/0/1 25,0 45x46` is the second child of the
/// first child of the layout 7.
fn scene() -> String {
    let mut out = String::from(HEAD);
    out += "Item {\n    id: root\n    width: 200; height: 150\n    Item {\n        id: all\n";
    for n in 0..LAYOUTS {
        writeln!(out, "        Case{n} {{ }}").unwrap();
    }
    out += r#"    }
    function walk(o, path) {
        for (let i = 0; i < o.children.length; i++) {
            const c = o.children[i]
            const at = path === "" ? "" + i : path + "/" + i
            console.warn("@" + at + " " + c.x + "," + c.y + " " + c.width + "x" + c.height)
            walk(c, at)
        }
    }
    Timer { interval: 50; running: true; onTriggered: root.walk(all, "") }
}
"#;
    out
}

fn ljos(dir: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_ljos"))
        .current_dir(dir)
        .args(args)
        .output()
        .expect("ljos runs");
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "ljos {args:?}: {}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    said
}

/// Where each item of the scene is, by its path.
fn geometry(dir: &Path, compat: &str) -> BTreeMap<String, String> {
    let picture = format!("{compat}.png");
    let said = ljos(
        dir,
        &[
            "render", ".", "--entry", "Main", "--compat", compat, "--settle", "200", "--size",
            "200x150", "--out", &picture,
        ],
    );
    // Each line is a string of the report: `"@7/0 0,0 70x40"`.
    said.split('"')
        .filter_map(|text| text.strip_prefix('@')?.split_once(' '))
        .map(|(path, at)| (path.to_owned(), at.to_owned()))
        .collect()
}

/// A project of `files`.
fn project<'a>(files: impl IntoIterator<Item = &'a (String, String)>) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in files {
        std::fs::write(dir.path().join(name), text).unwrap();
    }
    dir
}

/// What a file gives a layout that stays Qt's is written the same whoever
/// keeps it Qt's: another file that gives it children, or itself. Written
/// for the arrangement it would have been lowered to, it says what no one
/// reads as it is meant.
#[test]
fn what_a_kept_layout_is_given_is_written_the_same_whoever_keeps_it() {
    let kept: Vec<_> = (0..LAYOUTS)
        .map(|n| (n, files(n).1))
        .filter(|(_, files)| files.iter().any(|(name, _)| name.starts_with("Keeper")))
        .collect();
    let by_another = project(kept.iter().flat_map(|(_, files)| files));
    // Text it makes objects from may bind Qt's names, so it stays Qt's.
    let by_itself: Vec<(String, String)> = kept
        .iter()
        .flat_map(|(_, files)| files)
        .filter(|(name, _)| !name.starts_with("Keeper"))
        .map(|(name, text)| {
            let own = "{\n    function made(o) { return o.createQmlObject(\"\", o) }\n   ";
            let text = match name.starts_with("Field") {
                true => text.replacen('{', own, 1),
                false => text.clone(),
            };
            (name.clone(), text)
        })
        .collect();
    let by_itself = project(&by_itself);
    for dir in [&by_another, &by_itself] {
        ljos(dir.path(), &["migrate", "--write", "."]);
    }

    let mut compared = 0;
    for (n, files) in &kept {
        for dir in [&by_another, &by_itself] {
            let field = dir.path().join(format!("Field{n}.qml"));
            assert!(field.is_file(), "Field{n} is kept: {files:?}");
        }
        let case = format!("Case{n}.ljos");
        // One Ljós's arrangement could not take is kept for that.
        let Ok(another) = std::fs::read_to_string(by_another.path().join(&case)) else {
            continue;
        };
        compared += 1;
        let itself = std::fs::read_to_string(by_itself.path().join(&case))
            .unwrap_or_else(|e| panic!("{case}: {e}"));
        assert_eq!(another, itself, "{case}: {files:?}");
    }
    println!("compared {compared} of {}", kept.len());
    assert!(compared >= 20, "only {compared} files were compared");
}

#[test]
fn a_lowered_layout_is_laid_out_as_the_layout_it_was() {
    let cases: Vec<_> = (0..LAYOUTS).map(files).collect();
    let dir = project(cases.iter().flat_map(|(_, files)| files));
    std::fs::write(dir.path().join("Main.qml"), scene()).unwrap();

    let told = ljos(dir.path(), &["migrate", "."]);
    let is_lowered = |name: &str| {
        told.lines()
            .any(|line| line.starts_with(&format!("would lower ./{name} ")))
    };
    let (kept, lowered) = (geometry(dir.path(), "keep"), geometry(dir.path(), "lower"));

    let mut compared: BTreeMap<Through, usize> = BTreeMap::new();
    let mut wrong = String::new();
    let mut failures = 0;
    for (n, (through, files)) in cases.iter().enumerate() {
        let of = |all: &BTreeMap<String, String>| -> BTreeMap<String, String> {
            let within = format!("{n}/");
            all.iter()
                .filter(|(path, _)| path.starts_with(&within))
                .map(|(path, at)| (path.clone(), at.clone()))
                .collect()
        };
        let (was, is) = (of(&kept), of(&lowered));
        assert!(!was.is_empty(), "layout {n} says nothing: {files:?}");
        if files.iter().any(|(name, _)| is_lowered(name)) {
            *compared.entry(*through).or_default() += 1;
        }
        if was == is {
            continue;
        }
        failures += 1;
        if failures > 5 {
            continue;
        }
        writeln!(wrong, "\nlayout {n}:").unwrap();
        for (name, text) in files {
            let state = if is_lowered(name) { "lowered" } else { "kept" };
            writeln!(wrong, "{name}, {state}:\n{text}").unwrap();
        }
        for path in was
            .keys()
            .chain(is.keys().filter(|p| !was.contains_key(*p)))
        {
            if was.get(path) != is.get(path) {
                writeln!(wrong, "  {path}: {:?} is {:?}", was.get(path), is.get(path)).unwrap();
            }
        }
    }
    assert_eq!(failures, 0, "{failures} of {LAYOUTS} layouts moved{wrong}");
    println!("lowered and compared: {compared:?}");
    // A pass that kept every file would move nothing.
    for (through, least) in [
        (Through::Written, 80),
        (Through::Alias, 45),
        (Through::Root, 45),
        (Through::Inline, 30),
    ] {
        let of = compared.get(&through).copied().unwrap_or(0);
        assert!(of >= least, "only {of} {through:?} layouts were lowered");
    }
}
