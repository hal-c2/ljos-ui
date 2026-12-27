use ljos_syntax::Allocator;

use super::*;
use crate::CONTROLS;

/// A project with the directory `parts` and the module `Gauges`, each of
/// whose types is built on `Item`, and the file `Swatch.qml` beside it.
struct Project;

fn built_on_item() -> Root {
    Root {
        type_name: "Item".to_owned(),
        bindings: Vec::new(),
        values: Vec::new(),
        animated: Vec::new(),
        imports: vec!["QtQuick".to_owned()],
        imports_a_dir: false,
        properties: Vec::new(),
        declares: vec!["level".to_owned()],
        signals: Vec::new(),
        kept: false,
        kept_alone: false,
        under: Vec::new(),
        takes: None,
        gives: Vec::new(),
    }
}

impl Locals for Project {
    fn root(&self, name: &str) -> Option<Root> {
        (name == "Swatch").then(built_on_item)
    }

    fn module(&self, uri: &str) -> Option<ProjectModule> {
        (uri == "Gauges").then_some(ProjectModule::Files)
    }

    fn imported(&self, _from: Imported<'_>, name: &str) -> Option<Root> {
        (name != "Item").then(built_on_item)
    }

    fn controls_style(&self) -> Option<&str> {
        Some(CONTROLS_STYLE)
    }
}

fn scope_of(allocator: &Allocator, imports: &str) -> Scope<'static> {
    let source = allocator.alloc_str(&format!("{imports}\nItem {{ }}\n"));
    let parsed = ljos_syntax::parse(allocator, source);
    assert!(parsed.is_ok(), "{source}");
    let modules = Modules::new().expect("Qt's and Ljós's modules are described");
    let mut scope = Scope::new(modules, &Project);
    scope
        .read(&parsed.document.imports, None)
        .expect("imports read");
    scope
}

/// What `name` means in a file with `imports`, said short: the module of
/// the Qt type it is, `on T` for a file of the project built on `T`, or
/// the cause the file is kept for. A type of a module whose import stays is
/// the program's (Ljós's own are, to the pass) or as written (a style's
/// parts).
fn meaning(imports: &str, name: &str) -> String {
    let allocator = Allocator::default();
    match scope_of(&allocator, imports).ty(name, 0, 0) {
        Ok(Ty::Exact(t)) => format!("{}'s", t.module),
        Ok(Ty::Derived(t)) => format!("on {}", t.name),
        Ok(Ty::Native(..)) => "the program's".to_owned(),
        Ok(Ty::AsWritten(_)) => "as written".to_owned(),
        Ok(other) => format!("{other:?}"),
        Err(kept) => format!("{:?}", kept.cause),
    }
}

/// Of a Qt module's import and one of the project's that both have a name,
/// the last is the type, as the loader takes the last; and the lowered
/// file, whose Ljós import is on a line of its own, finds the same type or
/// is kept.
#[test]
fn the_last_import_with_a_name_is_what_it_means() {
    let parts = "import \"parts\"";
    // Qt's table has `Qt` among the builtins every file has, which it calls
    // `QML`; Ljós's own table, without them, files it under `QtQml`.
    let qt_global = if qt_types::has_qt_table() {
        "QML's"
    } else {
        "QtQml's"
    };
    for (imports, name, means) in [
        ("import QtQuick".to_owned(), "Rectangle", "QtQuick's"),
        (format!("import QtQuick\n{parts}"), "Rectangle", "on Item"),
        (format!("{parts}\nimport QtQuick"), "Rectangle", "QtQuick's"),
        // A module of the project is looked up as a directory is.
        (
            "import QtQuick\nimport QtQuick.Controls\nimport Gauges".to_owned(),
            "Button",
            "on Item",
        ),
        // QtQml's types are its own, and QtQuick only brings them, so the
        // project's comes before those wherever QtQuick is written.
        (
            format!("import QtQml\n{parts}\nimport QtQuick"),
            "Timer",
            "on Item",
        ),
        (
            format!("import QtQuick\n{parts}\nimport QtQml"),
            "Timer",
            "QtQml's",
        ),
        // Of a module imported twice, the last import is the one.
        (
            format!("import QtQuick\nimport QtQuick.Layouts\n{parts}\nimport QtQuick.Layouts"),
            "RowLayout",
            "QtQuick.Layouts's",
        ),
        (
            format!("import QtQuick.Layouts\n{parts}\nimport QtQuick"),
            "RowLayout",
            "on Item",
        ),
        // A file beside it, and a name nothing has.
        ("import QtQuick".to_owned(), "Swatch", "on Item"),
        ("import QtQuick".to_owned(), "Nothing", "Unknown"),
        // `Qt` is every file's.
        ("import QtQuick".to_owned(), "Qt", qt_global),
    ] {
        assert_eq!(meaning(&imports, name), means, "{name} in {imports:?}");
    }
}

/// Where the lowered file would find another type than Qt's file does, the
/// file is kept, and says which.
#[test]
fn a_name_the_lowered_file_finds_otherwise_keeps_the_file() {
    let parts = "import \"parts\"";
    for (imports, name, means) in [
        // QtQuick only brings QtQml's `Timer`, so in Qt the project's is
        // found; the lowered file has Ljos.Core on QtQuick's line, after it.
        (
            format!("{parts}\nimport QtQuick"),
            "Timer",
            r#"FoundFirst { name: "Timer", is: Some(Project), module: "Ljos.Core" }"#,
        ),
        // The file's own Ljos.Core import is the one the lowered file
        // keeps, before the project's import.
        (
            format!("import Ljos.Core\n{parts}\nimport QtQuick"),
            "Timer",
            "on Item",
        ),
        // The file's own Ljos.Core import is where each file finds the
        // name.
        (
            "import Ljos.Core\nimport QtQuick".to_owned(),
            "Timer",
            "the program's",
        ),
        (
            format!("{parts}\nimport Ljos.Core\nimport QtQuick"),
            "Timer",
            "the program's",
        ),
        // QtQuick.Shapes' line is emptied, and the project's import comes
        // before QtQuick's, which Ljos.Ui takes.
        (
            format!("import QtQuick.Shapes\n{parts}\nimport QtQuick"),
            "Shape",
            r#"FoundFirst { name: "Shape", is: Some(Project), module: "Ljos.Ui" }"#,
        ),
        // A name no Qt module the file imports has, that Ljos.Ui has.
        (
            "import QtQuick".to_owned(),
            "Shape",
            r#"FoundFirst { name: "Shape", is: None, module: "Ljos.Ui" }"#,
        ),
        (
            "import QtQuick\nimport QtQuick.Shapes".to_owned(),
            "Shape",
            "QtQuick.Shapes's",
        ),
    ] {
        assert_eq!(meaning(&imports, name), means, "{name} in {imports:?}");
    }
}

/// Ljós's name for a Qt type is given where the type is Qt's, and not
/// where a type of the project has its name.
#[test]
fn a_type_is_renamed_where_it_is_qts() {
    let allocator = Allocator::default();
    let renamed = |imports: &str| scope_of(&allocator, imports).renamed_type("MouseArea");
    assert_eq!(renamed("import QtQuick"), Some("PointerArea"));
    assert_eq!(
        renamed("import \"parts\"\nimport QtQuick"),
        Some("PointerArea")
    );
    assert_eq!(renamed("import QtQuick\nimport \"parts\""), None);
}

/// Qt finds a name in an import that has the type itself before one that
/// only brings it, whichever is written last. The lowered file takes the
/// last, so it finds the same type or is not written.
#[test]
fn an_import_that_only_brings_a_type_gives_way_to_one_that_has_it() {
    let parts = "import \"parts\"";
    let theirs_later = |name: &str, module: &str| {
        format!("FoundFirst {{ name: {name:?}, is: Some(Project), module: {module:?} }}")
    };
    let another_later = |qt: &str, module: &str| {
        format!("AnotherIsLater {{ name: \"Button\", qt: {qt:?}, module: {module:?} }}")
    };
    let controls = "import QtQuick.Controls";
    let basic = "import QtQuick.Controls.Basic";
    let templates = "import QtQuick.Templates";
    for (imports, name, means) in [
        // The controls with no style named are the style's.
        (format!("{controls}\n{parts}"), "Button", "on Item".into()),
        (
            format!("{parts}\n{controls}"),
            "Button",
            theirs_later("Button", CONTROLS),
        ),
        (
            format!("{parts}\n{controls} 2.15"),
            "Button",
            theirs_later("Button", CONTROLS),
        ),
        // A style by name has its own.
        (format!("{basic}\n{parts}"), "Button", "on Item".into()),
        (
            format!("{parts}\n{basic}"),
            "Button",
            "QtQuick.Controls.Basic's".into(),
        ),
        (
            format!("{controls}\n{templates}"),
            "Button",
            "as written".into(),
        ),
        (
            format!("{templates}\n{controls}"),
            "Button",
            another_later("QtQuick.Templates", CONTROLS),
        ),
        // The controls' first import takes the line.
        (
            format!("{basic}\n{templates}\n{basic}"),
            "Button",
            another_later("QtQuick.Controls.Basic", "QtQuick.Templates"),
        ),
        // `QtQuick.Window` has nothing of its own.
        (
            format!("import QtQuick\n{parts}\nimport QtQuick.Window"),
            "Item",
            "QtQuick's".into(),
        ),
        (
            format!("import QtQuick\n{parts}\nimport QtQuick.Window"),
            "Rectangle",
            "on Item".into(),
        ),
        // A model is QtQml.Models' own.
        (
            format!("import QtQuick\n{parts}\nimport QtQml.Models"),
            "ListModel",
            "QtQml.Models's".into(),
        ),
        (
            format!("import QtQuick\nimport QtQml.Models\n{parts}"),
            "ListModel",
            "on Item".into(),
        ),
    ] {
        assert_eq!(meaning(&imports, name), means, "{name} in {imports:?}");
    }
}

/// Of Ljós's type and an import's of the same name, the lowered file finds
/// the one on the later line.
#[test]
fn a_new_name_an_import_after_ljoss_has_is_taken() {
    let allocator = Allocator::default();
    let taken = |imports: &str| scope_of(&allocator, imports).taken("Row", 0);
    let layouts = "import QtQuick\nimport QtQuick.Layouts";
    assert_eq!(taken(layouts), None);
    assert_eq!(taken(&format!("import \"parts\"\n{layouts}")), None);
    assert_eq!(
        taken(&format!("{layouts}\nimport \"parts\"")),
        Some(Taker::Import)
    );
    assert_eq!(
        taken(&format!("{layouts}\nimport Gauges")),
        Some(Taker::Import)
    );
}
