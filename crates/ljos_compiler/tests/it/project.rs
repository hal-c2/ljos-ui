//! A project read from disk: its files, and the modules `qmldir` describes.

use crate::oracle;

use ljos_compiler::{Code, Severity, compile_project_with};
use ljos_ir::{CompiledFile, ObjectValue, TypeRef};
use oracle::Runtime;

#[test]
fn a_project_on_disk_compiles_file_by_file() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let root = dir.path();
    std::fs::create_dir_all(root.join("ui")).expect("ui");
    std::fs::create_dir_all(root.join("target")).expect("target");
    std::fs::write(
        root.join("Main.qml"),
        "import QtQuick\nimport App.Ui\nItem { Card { title: \"hi\" } }\n",
    )
    .expect("Main");
    std::fs::write(
        root.join("ui/Card.qml"),
        "import QtQuick\nRectangle { property string title }\n",
    )
    .expect("Card");
    std::fs::write(root.join("ui/qmldir"), "module App.Ui\nCard 1.0 Card.qml\n").expect("qmldir");
    // What a build leaves behind is not part of the project.
    std::fs::write(root.join("target/Stale.qml"), "Item {}\n").expect("stale");

    let results = compile_project_with(root, Runtime::new()).expect("readable");
    let keys: Vec<&str> = results.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(keys, ["Main", "ui/Card"]);

    let main = results[0].result.as_ref().expect("Main compiles");
    assert!(
        main.diagnostics
            .iter()
            .all(|d| d.severity != Severity::Error),
        "{:?}",
        main.diagnostics
    );
    let card = &main.file.components[0].objects[1];
    assert_eq!(
        card.ty,
        TypeRef::Component {
            file: "ui/Card".into(),
            inline: None
        }
    );
    assert_eq!(
        main.file.components[0].objects[0].children,
        [ObjectValue::Object(ljos_ir::ObjIdx(1))]
    );

    // What is compiled is what a shipped program loads.
    let bytes = main.file.to_bytes().expect("serialises");
    assert_eq!(CompiledFile::from_bytes(&bytes).expect("loads"), main.file);
}

#[test]
fn a_missing_directory_is_an_error() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let missing = dir.path().join("nowhere");
    let error = compile_project_with(&missing, Runtime::new()).expect_err("no such directory");
    assert!(error.to_string().contains("nowhere"), "{error}");
}

#[test]
fn a_file_with_errors_is_kept_and_says_what_was_wrong() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let root = dir.path();
    std::fs::write(
        root.join("Main.qml"),
        "import QtQuick\nItem {\n    width: 1 +\n    height: 2\n    Card {}\n}\n",
    )
    .expect("Main");
    std::fs::write(root.join("Card.qml"), "import QtQuick\nItem {\n").expect("Card");

    let project = ljos_compiler::Project::load(root, Runtime::new()).expect("readable");
    let front = project.front();
    // Both are known to the others, in part.
    assert!(front.has("Main") && front.has("Card"));
    assert!(front.is_partial("Main") && front.is_partial("Card"));
    assert!(!front.diagnostics("Main").is_empty());
    assert!(
        front
            .diagnostics("Main")
            .iter()
            .all(|error| error.code == ljos_front::Code::Syntax)
    );
}

#[cfg(unix)]
#[test]
fn a_file_the_compile_cannot_read_is_said_with_why() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let (root, outside) = (dir.path().join("app"), dir.path().join("elsewhere"));
    std::fs::create_dir_all(&root).expect("app");
    std::fs::create_dir_all(&outside).expect("elsewhere");
    std::fs::write(root.join("Main.qml"), "import QtQuick\nItem {}\n").expect("Main");
    std::fs::write(root.join("Garbled.qml"), b"Item { \xff\xfe }").expect("Garbled");
    std::fs::write(outside.join("Lost.qml"), "import QtQuick\nItem {}\n").expect("Lost");
    std::os::unix::fs::symlink(outside.join("Lost.qml"), root.join("Lost.qml")).expect("link");

    let results = compile_project_with(&root, Runtime::new()).expect("readable");
    let said = |key: &str| {
        let file = results.iter().find(|r| r.key == key).expect(key);
        let diagnostics = file.result.as_ref().expect_err("left out");
        assert!(
            diagnostics
                .iter()
                .all(|d| d.code == ljos_compiler::Code::LeftOut && d.severity == Severity::Warning),
            "{diagnostics:?}"
        );
        ljos_compiler::failure_reason(diagnostics)
    };
    assert!(results.iter().any(|r| r.key == "Main" && r.result.is_ok()));
    assert!(said("Garbled").contains("not UTF-8"), "{}", said("Garbled"));
    assert!(said("Lost").contains("a link"), "{}", said("Lost"));
}

#[test]
fn several_roots_are_keyed_each_from_its_own_and_the_earlier_wins() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let app = dir.path().join("app");
    let shared = dir.path().join("shared");
    std::fs::create_dir_all(&app).expect("app");
    std::fs::create_dir_all(shared.join("Lib")).expect("Lib");
    std::fs::write(
        app.join("Main.qml"),
        "import QtQuick\nimport Lib\nItem { Brick {} }\n",
    )
    .expect("Main");
    std::fs::write(
        shared.join("Lib/qmldir"),
        "module Lib\nBrick 1.0 Brick.qml\n",
    )
    .expect("qmldir");
    std::fs::write(
        shared.join("Lib/Brick.qml"),
        "import QtQuick\nRectangle {}\n",
    )
    .expect("Brick");
    // The same key in the later root is not the one used.
    std::fs::write(shared.join("Main.qml"), "import QtQuick\nText {}\n").expect("shadowed");

    let results =
        ljos_compiler::compile_roots_with(&[&app, &shared], Runtime::new()).expect("readable");
    let keys: Vec<&str> = results.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(keys, ["Lib/Brick", "Main"]);
    let main = results[1].usable().expect("Main compiles");
    assert_eq!(
        main.file.components[0].objects[1].ty,
        TypeRef::Component {
            file: "Lib/Brick".into(),
            inline: None
        }
    );
}

fn write_tree(root: &std::path::Path, files: &[(&str, &str)]) {
    for (name, text) in files {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().expect("a directory")).expect("made");
        std::fs::write(path, text).expect("written");
    }
}

/// As Qt loads a program: the entry's directory, the directories it
/// imports, the project's modules it imports and the ones its files are
/// types of, and nothing else, until the program reaches more.
#[test]
fn an_opened_project_reads_what_its_entry_reaches() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let root = dir.path();
    write_tree(
        root,
        &[
            (
                "app/Main.qml",
                "import QtQuick\nimport \"parts\"\nimport App.Ui\n\
                 Item { Sibling {} Panel {} Card {} Room {} }\n",
            ),
            ("app/Sibling.qml", "import QtQuick\nItem {}\n"),
            ("app/parts/Panel.qml", "import QtQuick\nItem {}\n"),
            // The entry is a type of this module, which has a file
            // elsewhere: what the entry sees as its neighbour.
            (
                "app/CMakeLists.txt",
                "qt_add_qml_module(app URI App QML_FILES Main.qml views/Room.qml)\n",
            ),
            ("app/views/Room.qml", "import QtQuick\nItem {}\n"),
            (
                "ui/qmldir",
                "module App.Ui\nCard 1.0 Card.qml\nDeep 1.0 inner/Deep.qml\n",
            ),
            ("ui/Card.qml", "import QtQuick\nItem { Deep {} }\n"),
            ("ui/inner/Deep.qml", "import QtQuick\nItem {}\n"),
            // A module nothing imports, and files nothing names.
            ("kit/qmldir", "module Kit\nKnob 1.0 Knob.qml\n"),
            ("kit/Knob.qml", "import QtQuick\nItem {}\n"),
            (
                "stray/Stray.qml",
                "import QtQuick\nItem { NoSuchThing {} }\n",
            ),
            ("stray/Broken.qml", "import QtQuick\nItem {\n"),
        ],
    );
    let mut project = ljos_compiler::Project::open(root, Runtime::new()).expect("readable");
    assert_eq!(
        project.files().count(),
        0,
        "nothing is read before it is reached"
    );
    project.reach("app/Main");
    let files: Vec<&str> = project.files().collect();
    assert_eq!(
        files,
        [
            "app/Main",
            "app/Sibling",
            "app/parts/Panel",
            "app/views/Room",
            "ui/Card",
            "ui/inner/Deep",
        ]
    );
    let main = ljos_compiler::compile_file(&project, "app/Main").expect("compiles");
    assert!(
        main.diagnostics.is_empty(),
        "every type is found: {:?}",
        main.diagnostics
    );
    let card = ljos_compiler::compile_file(&project, "ui/Card").expect("compiles");
    assert!(card.diagnostics.is_empty(), "{:?}", card.diagnostics);
    assert!(!project.has_read("stray"));

    // A file the program reaches later, by its URL.
    assert_eq!(
        project.reach("stray/Stray"),
        ["stray/Broken", "stray/Stray"]
    );
    assert!(project.has_read("stray"));
    assert!(
        project.reach("app/Main").is_empty(),
        "each file is read once"
    );
}

/// A directory with both a `qmldir` and a `CMakeLists.txt` that name a type
/// by different files: a program reads the `qmldir`, so its file is the
/// type, whether the project is read whole or as the entry reaches it.
#[test]
fn the_qmldir_says_which_file_a_type_is_over_the_build() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let root = dir.path();
    write_tree(
        root,
        &[
            ("qmldir", "module Demo\nDisplay 1.0 content/Display2.qml\n"),
            (
                "CMakeLists.txt",
                "qt_add_qml_module(demo URI Demo QML_FILES Main.qml content/Display.qml)\n",
            ),
            ("Main.qml", "import QtQuick\nItem { Display {} }\n"),
            ("content/Display.qml", "import QtQuick\nItem {}\n"),
            ("content/Display2.qml", "import QtQuick\nRectangle {}\n"),
        ],
    );
    let display = TypeRef::Component {
        file: "content/Display2".into(),
        inline: None,
    };

    let results = compile_project_with(root, Runtime::new()).expect("readable");
    let main = results.iter().find(|r| r.key == "Main").expect("Main");
    let main = main.usable().expect("Main compiles");
    assert_eq!(main.file.components[0].objects[1].ty, display);

    let mut project = ljos_compiler::Project::open(root, Runtime::new()).expect("readable");
    project.reach("Main");
    let main = ljos_compiler::compile_file(&project, "Main").expect("compiles");
    assert_eq!(main.file.components[0].objects[1].ty, display);
}

/// The scripts among a module's `QML_FILES` are listed in the `qmldir` its
/// build writes, which a project's source has none of.
#[test]
fn a_script_a_build_keeps_with_its_module_is_known_by_its_name() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let root = dir.path();
    write_tree(
        root,
        &[
            (
                "shop/CMakeLists.txt",
                "set_source_files_properties(costs.js PROPERTIES QT_QML_SOURCE_TYPENAME Costs)\n\
                 qt_add_qml_module(shop URI Shop VERSION 1.0\n    \
                 QML_FILES Badge.qml Prices.js costs.js helper.js)\n",
            ),
            (
                "shop/Badge.qml",
                "import QtQuick\nItem { width: Prices.vat(1) }\n",
            ),
            ("shop/Prices.js", "function vat(n) { return n / 4 }\n"),
            ("shop/costs.js", "function rent() { return 9 }\n"),
            ("shop/helper.js", "function help() { return 1 }\n"),
            (
                "Main.qml",
                "import QtQuick\nimport Shop\nimport Shop as S\n\
                 Item { width: Prices.vat(1); height: S.Costs.rent(); Badge { } }\n",
            ),
            (
                "Other.qml",
                "import QtQuick\nimport Shop\nItem { width: helper.help() }\n",
            ),
        ],
    );
    let mut project = ljos_compiler::Project::open(root, Runtime::new()).expect("readable");
    project.reach("Main");
    project.reach("Other");
    for key in ["Main", "shop/Badge"] {
        let compiled = ljos_compiler::compile_file(&project, key).expect("compiles");
        let said = &compiled.diagnostics;
        assert!(said.is_empty(), "{key}: {said:#?}");
    }
    // A name in lower case is none the module gives.
    let other = ljos_compiler::compile_file(&project, "Other").expect("compiles");
    let said: Vec<_> = other.diagnostics.iter().map(|d| d.code).collect();
    assert_eq!(said, [ljos_compiler::Code::UnresolvedName]);
}

#[test]
fn a_file_whose_module_has_an_error_is_refused_with_the_modules_place() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("bad.ts"),
        "export const limit: number = \"10\"\n",
    )
    .expect("bad.ts");
    std::fs::write(
        dir.path().join("Main.qml"),
        "import QtQuick\nimport \"bad.ts\" as Bad\nItem { property var n: Bad.limit }\n",
    )
    .expect("Main");
    let results =
        ljos_compiler::compile_roots_with(&[dir.path()], Runtime::new()).expect("readable");
    let main = results.iter().find(|r| r.key == "Main").expect("Main");
    let why = main.usable().expect_err("its module has an error");
    assert!(why.starts_with("bad.ts:1:14: "), "{why}");
}

/// The build that keeps a module's files may be above the directory an
/// import finds its types in: it is no stand-in for that module.
#[test]
fn a_build_above_a_modules_directory_keeps_the_modules_files() {
    for (dir_of_build, build, address) in [
        (
            "",
            "qt_add_qml_module(app URI App RESOURCES icons/logo.png)\n",
            "qrc:/qt/qml/App/icons/logo.png",
        ),
        (
            "",
            "qt_add_qml_module(app URI App RESOURCE_PREFIX / QML_FILES Main.qml \
             RESOURCES icons/logo.png)\n",
            "qrc:/App/icons/logo.png",
        ),
        (
            "Company/",
            "qt_add_qml_module(app URI Company.App RESOURCES icons/logo.png)\n",
            "qrc:/qt/qml/Company/App/icons/logo.png",
        ),
    ] {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let root = dir.path();
        let uri = format!("{}App", dir_of_build.replace('/', "."));
        let at = |name: &str| format!("{dir_of_build}{name}");
        write_tree(
            root,
            &[
                (&at("CMakeLists.txt"), build),
                (&at("Main.qml"), "import QtQuick\nItem {}\n"),
                (&at("icons/logo.png"), "png\n"),
                (
                    &at("App/qmldir"),
                    &format!("module {uri}\nRing 1.0 Ring.qml\n"),
                ),
                (&at("App/Ring.qml"), "import QtQuick\nItem {}\n"),
            ],
        );
        let named = vec![(address.to_owned(), root.join(at("icons/logo.png")))];

        assert_eq!(ljos_compiler::resources(root).expect("readable"), named);
        let project = ljos_compiler::Project::open(root, Runtime::new()).expect("readable");
        assert_eq!(project.resources(), named.as_slice());
    }
}

/// A stand-in of a module kept beside the real one (`old/` here) is not
/// what an import finds, so its files are not at the module's address.
#[test]
fn a_modules_address_is_the_directory_an_import_sees() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let root = dir.path();
    write_tree(
        root,
        &[
            ("Shapes/qmldir", "module Shapes\nRing 1.0 Ring.qml\n"),
            ("Shapes/Ring.qml", "import QtQuick\nItem {}\n"),
            ("old/qmldir", "module Shapes\nRing 1.0 Ring.qml\n"),
            ("old/Ring.qml", "import QtQuick\nItem {}\n"),
        ],
    );
    let home = vec![("qrc:/qt/qml/Shapes".to_owned(), root.join("Shapes"))];

    assert_eq!(ljos_compiler::resource_dirs(root).expect("readable"), home);
    let project = ljos_compiler::Project::open(root, Runtime::new()).expect("readable");
    assert_eq!(project.resource_dirs(), home.as_slice());
}

#[test]
fn a_file_a_build_keeps_has_a_modules_address_only_where_an_import_sees_it() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let root = dir.path();
    write_tree(
        root,
        &[
            ("Shapes/qmldir", "module Shapes\nRing 1.0 Ring.qml\n"),
            ("Shapes/Ring.qml", "import QtQuick\nItem {}\n"),
            (
                "Shapes/CMakeLists.txt",
                "qt_add_qml_module(shapes URI Shapes RESOURCES new.csv)\n",
            ),
            ("Shapes/new.csv", "new\n"),
            (
                "old/CMakeLists.txt",
                "qt_add_qml_module(old_shapes URI Shapes RESOURCES old.csv)\n\
                 qt_add_resources(app data PREFIX /data FILES alone.csv)\n",
            ),
            ("old/old.csv", "old\n"),
            ("old/alone.csv", "alone\n"),
        ],
    );
    let mut named = vec![
        (
            "qrc:/qt/qml/Shapes/new.csv".to_owned(),
            root.join("Shapes/new.csv"),
        ),
        // Kept by itself, so no module's selection touches it.
        ("qrc:/data/alone.csv".to_owned(), root.join("old/alone.csv")),
    ];
    named.sort();

    let mut found = ljos_compiler::resources(root).expect("readable");
    found.sort();
    assert_eq!(found, named);
    let project = ljos_compiler::Project::open(root, Runtime::new()).expect("readable");
    let mut opened = project.resources().to_vec();
    opened.sort();
    assert_eq!(opened, named);
}

#[test]
fn only_the_context_d_ts_at_the_root_is_read() {
    // docs/DIALECT.md §5.1: a `context.d.ts` anywhere else is read by no
    // loader, unless a `context.js` beside it makes it that file's own.
    let dir = tempfile::tempdir().expect("a temporary directory");
    let root = dir.path();
    std::fs::create_dir_all(root.join("parts")).expect("parts");
    std::fs::create_dir_all(root.join("logic")).expect("logic");
    let context = "declare const titlesModel: readonly string[];\n";
    let files = [
        ("context.d.ts", context),
        ("parts/context.d.ts", context),
        ("logic/context.js", "function f() { return 1 }\n"),
        (
            "logic/context.d.ts",
            "export declare function f(): number;\n",
        ),
        ("Main.ljos", "import Ljos.Ui\nItem {}\n"),
    ];
    for (path, text) in files {
        std::fs::write(root.join(path), text).expect("write");
    }
    let read = |project: &ljos_compiler::Project<Runtime>| {
        let mut keys: Vec<String> = project.declarations().map(|(k, _)| k.to_owned()).collect();
        keys.sort_unstable();
        keys
    };
    let want = ["context.d.ts", "logic/context.d.ts"];

    let opened = ljos_compiler::Project::open(root, Runtime::new()).expect("readable");
    assert_eq!(read(&opened), want, "open");

    let loaded = ljos_compiler::Project::load_roots(&[root], Runtime::new()).expect("readable");
    assert_eq!(read(&loaded), want, "load_roots");

    let texts: std::collections::BTreeMap<String, String> = files
        .iter()
        .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()))
        .collect();
    let from_texts = ljos_compiler::Project::load_texts(&texts, None, Runtime::new());
    assert_eq!(read(&from_texts), want, "load_texts");
}

#[test]
fn a_run_reads_the_ljos_file_of_two_of_one_name_and_a_check_is_told_the_clash() {
    let dir = tempfile::tempdir().unwrap();
    write_tree(
        dir.path(),
        &[
            ("Pad.qml", "import QtQuick\nItem { }\n"),
            ("Pad.ljos", "import Ljos.Ui\nItem { }\n"),
        ],
    );
    let run = ljos_compiler::compile_roots_to_run(&[dir.path()], Runtime::new()).unwrap();
    let (left_out, read): (Vec<_>, Vec<_>) = run.iter().partition(|r| r.replaced);
    assert_eq!(read.len(), 1);
    let compiled = read[0].result.as_ref().expect("the `.ljos` file compiles");
    assert_eq!(compiled.diagnostics, []);
    assert_eq!(left_out.len(), 1);
    assert_eq!(left_out[0].name(), "Pad.qml");
    let said = left_out[0].result.as_ref().unwrap_err();
    assert_eq!(said.len(), 1);
    assert!(said[0].severity == Severity::Warning, "{said:?}");
    assert_eq!(said[0].message, "`Pad.ljos` is read in its place");

    let check = ljos_compiler::compile_roots_with(&[dir.path()], Runtime::new()).unwrap();
    assert_eq!(check.len(), 2);
    for file in &check {
        let said = match &file.result {
            Ok(compiled) => &compiled.diagnostics,
            Err(diagnostics) => diagnostics,
        };
        assert!(
            said.iter()
                .any(|d| d.severity == Severity::Error && d.code == Code::FileClash),
            "{}: {said:?}",
            file.name()
        );
    }
}

/// What is not text, so no source.
const NOT_TEXT: &[u8] = b"Item { \xff\xfe }";

/// What was said of a file.
type Said = Vec<(Code, String)>;

/// What was said of each file, in order, and whether another has its key.
fn said(files: &[ljos_compiler::FileResult]) -> Vec<(String, bool, Said)> {
    files
        .iter()
        .map(|file| {
            let said = match &file.result {
                Ok(compiled) => &compiled.diagnostics,
                Err(diagnostics) => diagnostics,
            };
            let said = said.iter().map(|d| (d.code, d.message.clone())).collect();
            (file.name(), file.replaced, said)
        })
        .collect()
}

#[test]
fn a_ljos_file_that_cannot_be_read_is_said_to_be_and_the_qml_one_is_not_read_for_it() {
    let dir = tempfile::tempdir().unwrap();
    write_tree(dir.path(), &[("Pad.qml", "import QtQuick\nItem { }\n")]);
    std::fs::write(dir.path().join("Pad.ljos"), NOT_TEXT).unwrap();
    let in_place = "`Pad.ljos` has its name, and cannot be read";

    let mut run = ljos_compiler::compile_roots_to_run(&[dir.path()], Runtime::new()).unwrap();
    assert!(run.iter().all(|file| file.result.is_err()));
    run.sort_by_key(ljos_compiler::FileResult::name);
    assert_eq!(
        said(&run),
        [
            (
                "Pad.ljos".to_owned(),
                false,
                vec![(Code::LeftOut, "not UTF-8".to_owned())]
            ),
            (
                "Pad.qml".to_owned(),
                true,
                vec![(Code::LeftOut, in_place.to_owned())]
            ),
        ]
    );

    let check = ljos_compiler::compile_roots_with(&[dir.path()], Runtime::new()).unwrap();
    assert_eq!(check.len(), 2);
    for (name, _, said) in said(&check) {
        assert!(
            said.iter().any(|(code, _)| *code == Code::FileClash),
            "{name}: {said:?}"
        );
        let unread = said.contains(&(Code::LeftOut, "not UTF-8".to_owned()));
        assert_eq!(unread, name == "Pad.ljos", "{name}: {said:?}");
    }

    let mut on_demand = ljos_compiler::Project::open(dir.path(), Runtime::new()).unwrap();
    on_demand.reach("Pad");
    assert_eq!(on_demand.source("Pad"), None);
    let left_out: Vec<(String, &str)> = on_demand
        .left_out()
        .map(|(_, path, why)| (path.file_name().unwrap().to_string_lossy().into(), why))
        .collect();
    assert_eq!(
        left_out,
        [
            ("Pad.ljos".to_owned(), "not UTF-8"),
            ("Pad.qml".to_owned(), in_place)
        ]
    );
}

#[test]
fn a_file_that_cannot_be_read_is_said_to_be_where_a_later_directorys_is_read() {
    let top = tempfile::tempdir().unwrap();
    write_tree(top.path(), &[("app/Pad.qml", "import QtQuick\nItem { }\n")]);
    let (user, app) = (top.path().join("user"), top.path().join("app"));
    std::fs::create_dir(&user).unwrap();
    std::fs::write(user.join("Pad.ljos"), NOT_TEXT).unwrap();
    let roots = [user.as_path(), app.as_path()];
    let run = ljos_compiler::compile_roots_to_run(&roots, Runtime::new()).unwrap();
    assert_eq!(
        said(&run),
        [
            ("Pad.qml".to_owned(), false, vec![]),
            (
                "Pad.ljos".to_owned(),
                true,
                vec![(Code::LeftOut, "not UTF-8".to_owned())]
            ),
        ]
    );
}

#[test]
fn an_earlier_directorys_file_is_read_over_a_later_ones_whichever_extension_each_has() {
    let top = tempfile::tempdir().unwrap();
    write_tree(
        top.path(),
        &[
            ("user/Pad.qml", "import QtQuick\nItem { }\n"),
            ("app/Pad.ljos", "import Ljos.Ui\nItem { }\n"),
        ],
    );
    let (user, app) = (top.path().join("user"), top.path().join("app"));
    for (roots, name) in [([&user, &app], "Pad.qml"), ([&app, &user], "Pad.ljos")] {
        let roots = roots.map(|r| r.as_path());
        let run = ljos_compiler::compile_roots_to_run(&roots, Runtime::new()).unwrap();
        let names: Vec<String> = run.iter().map(ljos_compiler::FileResult::name).collect();
        assert_eq!(names, [name]);
        assert!(run[0].result.is_ok());
    }
}

/// The files `project` left out, each by its name and with why.
fn left_out(project: &ljos_compiler::Project<Runtime>) -> Vec<(String, String)> {
    project
        .left_out()
        .map(|(_, path, why)| {
            let name = path.file_name().unwrap().to_string_lossy();
            (name.into_owned(), why.to_owned())
        })
        .collect()
}

#[test]
fn a_script_that_cannot_be_read_is_said_to_be_and_is_an_error_where_it_is_imported() {
    let dir = tempfile::tempdir().unwrap();
    write_tree(
        dir.path(),
        &[
            (
                "Main.qml",
                "import QtQuick\nimport \"calc.js\" as Calc\nItem { width: Calc.side() }\n",
            ),
            (
                "Far.qml",
                "import QtQuick\nimport \"names.js\" as Names\nItem { width: Names.side() }\n",
            ),
            (
                "names.js",
                ".import \"calc.js\" as Calc\nfunction side() { return Calc.side() }\n",
            ),
            (
                "Work.ljos",
                "import Ljos.Ui\nItem { Worker { module: \"./work.lts\" } }\n",
            ),
        ],
    );
    std::fs::write(dir.path().join("calc.js"), NOT_TEXT).unwrap();
    std::fs::write(dir.path().join("work.lts"), NOT_TEXT).unwrap();
    let unread = |name: &str| {
        (
            name.to_owned(),
            true,
            vec![(Code::LeftOut, "not UTF-8".to_owned())],
        )
    };
    let roots = [dir.path()];
    for files in [
        ljos_compiler::compile_roots_to_run(&roots, Runtime::new()).unwrap(),
        ljos_compiler::compile_roots_with(&roots, Runtime::new()).unwrap(),
    ] {
        let said = said(&files);
        for name in ["calc.js", "work.lts"] {
            assert!(said.contains(&unread(name)), "{name}: {said:?}");
        }
        for (name, code, why) in [
            (
                "Main.qml",
                Code::ScriptUnavailable,
                "the script \"calc.js\" is unavailable: it is not UTF-8",
            ),
            (
                "Far.qml",
                Code::ScriptUnavailable,
                "the script \"names.js\" is unavailable: \"names.js\" imports \"calc.js\", \
                 which is not UTF-8",
            ),
            (
                "Work.ljos",
                Code::WorkerModule,
                "the worker module \"./work.lts\" is unavailable: it is not UTF-8",
            ),
        ] {
            let (_, _, of) = said.iter().find(|(of, ..)| of == name).expect(name);
            assert!(of.contains(&(code, why.to_owned())), "{name}: {of:?}");
        }
    }

    // One read as its files are reached has every script from the start.
    let on_demand = ljos_compiler::Project::open(dir.path(), Runtime::new()).unwrap();
    assert_eq!(
        left_out(&on_demand),
        ["calc.js", "work.lts"].map(|name| (name.to_owned(), "not UTF-8".to_owned()))
    );
}

#[test]
fn a_module_that_imports_one_that_cannot_be_read_is_told_so() {
    let dir = tempfile::tempdir().unwrap();
    write_tree(
        dir.path(),
        &[(
            "a.lts",
            "import { b } from \"./b.lts\"\nexport function a(): number { return b() }\n",
        )],
    );
    std::fs::write(dir.path().join("b.lts"), NOT_TEXT).unwrap();
    let modules = ljos_compiler::lts_modules(dir.path()).unwrap();
    let said: Vec<&str> = modules[0]
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::ScriptUnavailable)
        .map(|d| d.message.as_str())
        .collect();
    assert_eq!(
        said,
        ["the module \"./b.lts\" is unavailable: it is not UTF-8"]
    );
}

#[test]
fn a_shader_and_declarations_that_cannot_be_read_are_said_to_be() {
    let dir = tempfile::tempdir().unwrap();
    write_tree(dir.path(), &[("calc.js", "function side() { return 1 }\n")]);
    for name in ["glow.frag", "calc.d.ts", "alone.d.ts"] {
        std::fs::write(dir.path().join(name), NOT_TEXT).unwrap();
    }
    // Declarations of no script are read by nothing, so nothing is said.
    let names = ["calc.d.ts", "glow.frag"];
    let run = ljos_compiler::compile_roots_to_run(&[dir.path()], Runtime::new()).unwrap();
    let told: Vec<String> = run.iter().map(ljos_compiler::FileResult::name).collect();
    assert_eq!(told, names);
    let on_demand = ljos_compiler::Project::open(dir.path(), Runtime::new()).unwrap();
    assert_eq!(
        left_out(&on_demand),
        names.map(|name| (name.to_owned(), "not UTF-8".to_owned()))
    );
}

/// The type a shader is is not known without its text, so why it was not
/// read is said first, at the import.
#[test]
fn a_shader_that_cannot_be_read_is_an_error_where_it_is_imported() {
    let dir = tempfile::tempdir().unwrap();
    write_tree(
        dir.path(),
        &[
            (
                "Main.ljos",
                "import Ljos.Ui\nimport \"glow.frag\" as Glow\nItem { Glow { } }\n",
            ),
            (
                "Old.qml",
                "import QtQuick\nimport \"shaders/ripple.wgsl\" as Ripple\nItem { Ripple { } }\n",
            ),
            (
                "ui/Card.ljos",
                "import Ljos.Ui\nimport \"../shaders/ripple.wgsl\" as Ripple\nItem { Ripple { } }\n",
            ),
            // One that is read, and one that is not there.
            (
                "Still.ljos",
                "import Ljos.Ui\nimport \"still.wgsl\" as Still\nItem { Still { } }\n",
            ),
            (
                "still.wgsl",
                "@fragment fn main() -> @location(0) vec4f { return vec4f(1.0); }\n",
            ),
            (
                "Gone.ljos",
                "import Ljos.Ui\nimport \"gone.frag\" as Gone\nItem { Gone { } }\n",
            ),
        ],
    );
    std::fs::create_dir(dir.path().join("shaders")).unwrap();
    for name in ["glow.frag", "shaders/ripple.wgsl"] {
        std::fs::write(dir.path().join(name), NOT_TEXT).unwrap();
    }
    let importers = [
        ("Main.ljos", "glow.frag"),
        ("Old.qml", "shaders/ripple.wgsl"),
        ("ui/Card.ljos", "../shaders/ripple.wgsl"),
    ];
    let told = |name: &str, path: &str, of: &[ljos_compiler::Diagnostic]| {
        let first = of.first().expect(name);
        assert_eq!(
            (first.code, first.message.as_str(), first.span.line),
            (
                Code::ScriptUnavailable,
                format!("the shader \"{path}\" is unavailable: it is not UTF-8").as_str(),
                2
            ),
            "{name}: {of:?}"
        );
        assert!(
            of[1..].iter().any(|d| d.code == Code::UnknownType),
            "{name}: {of:?}"
        );
    };
    let roots = [dir.path()];
    for files in [
        ljos_compiler::compile_roots_to_run(&roots, Runtime::new()).unwrap(),
        ljos_compiler::compile_roots_with(&roots, Runtime::new()).unwrap(),
    ] {
        let of = |name: &str| match &files.iter().find(|f| f.name() == name).expect(name).result {
            Ok(compiled) => compiled.diagnostics.clone(),
            Err(diagnostics) => diagnostics.clone(),
        };
        for (name, path) in importers {
            told(name, path, &of(name));
        }
        for name in ["glow.frag", "shaders/ripple.wgsl"] {
            let of = of(name);
            assert_eq!(of.len(), 1, "{name}: {of:?}");
            assert_eq!(
                (of[0].code, of[0].message.as_str()),
                (Code::LeftOut, "not UTF-8")
            );
        }
        let codes = |name: &str| of(name).iter().map(|d| d.code).collect::<Vec<_>>();
        let still = codes("Still.ljos");
        assert!(!still.contains(&Code::ScriptUnavailable), "{still:?}");
        assert!(!still.contains(&Code::UnknownType), "{still:?}");
        let gone = codes("Gone.ljos");
        assert!(!gone.contains(&Code::ScriptUnavailable), "{gone:?}");
        assert!(gone.contains(&Code::UnknownType), "{gone:?}");
    }

    // One read as its files are reached says the same of each.
    let mut on_demand = ljos_compiler::Project::open(dir.path(), Runtime::new()).unwrap();
    for (name, path) in importers {
        let key = name.rsplit_once('.').unwrap().0;
        on_demand.reach(key);
        let of = match ljos_compiler::compile_file(&on_demand, key) {
            Ok(compiled) => compiled.diagnostics,
            Err(diagnostics) => diagnostics,
        };
        told(name, path, &of);
    }
}

#[test]
fn a_script_that_cannot_be_read_is_said_to_be_where_a_later_directorys_is_read() {
    let top = tempfile::tempdir().unwrap();
    write_tree(
        top.path(),
        &[
            (
                "app/Main.qml",
                "import QtQuick\nimport \"calc.js\" as Calc\nItem { width: Calc.side() }\n",
            ),
            ("app/calc.js", "function side() { return 1 }\n"),
        ],
    );
    let (user, app) = (top.path().join("user"), top.path().join("app"));
    std::fs::create_dir(&user).unwrap();
    std::fs::write(user.join("calc.js"), NOT_TEXT).unwrap();
    let main = ("Main.qml".to_owned(), false, vec![]);
    let run = |roots: [&std::path::Path; 2]| {
        said(&ljos_compiler::compile_roots_to_run(&roots, Runtime::new()).unwrap())
    };
    assert_eq!(
        run([&user, &app]),
        [
            main.clone(),
            (
                "calc.js".to_owned(),
                true,
                vec![(Code::LeftOut, "not UTF-8".to_owned())]
            ),
        ]
    );
    // Under one that is read it would not be read if it could be.
    assert_eq!(run([&app, &user]), [main]);
}

#[cfg(unix)]
#[test]
fn a_ljos_file_that_is_a_link_is_said_to_be_and_the_qml_one_is_not_read_for_it() {
    let top = tempfile::tempdir().unwrap();
    write_tree(
        top.path(),
        &[
            ("app/Pad.qml", "import QtQuick\nItem { }\n"),
            ("elsewhere/Pad.ljos", "import Ljos.Ui\nItem { }\n"),
            ("elsewhere/calc.js", "function side() { return 1 }\n"),
        ],
    );
    let (app, elsewhere) = (top.path().join("app"), top.path().join("elsewhere"));
    for name in ["Pad.ljos", "calc.js"] {
        std::os::unix::fs::symlink(elsewhere.join(name), app.join(name)).unwrap();
    }
    // It leads nowhere, and has its name.
    std::os::unix::fs::symlink(elsewhere.join("None.ljos"), app.join("None.ljos")).unwrap();
    let link = "a link, which the compile does not follow".to_owned();
    let in_place = "`Pad.ljos` has its name, and is a link, which is not followed".to_owned();

    let run = ljos_compiler::compile_roots_to_run(&[&app], Runtime::new()).unwrap();
    let mut told = said(&run);
    told.sort_by(|a, b| a.0.cmp(&b.0));
    let left = |name: &str, replaced: bool, why: &String| {
        (
            name.to_owned(),
            replaced,
            vec![(Code::LeftOut, why.clone())],
        )
    };
    assert_eq!(
        told,
        [
            left("None.ljos", false, &link),
            left("Pad.ljos", false, &link),
            left("Pad.qml", true, &in_place),
            left("calc.js", true, &link),
        ]
    );

    let check = said(&ljos_compiler::compile_roots_with(&[&app], Runtime::new()).unwrap());
    for name in ["Pad.ljos", "Pad.qml"] {
        let (_, _, of) = check.iter().find(|(of, ..)| of == name).expect(name);
        assert!(
            of.iter().any(|(code, _)| *code == Code::FileClash),
            "{name}: {of:?}"
        );
    }

    let mut on_demand = ljos_compiler::Project::open(&app, Runtime::new()).unwrap();
    on_demand.reach("Pad");
    assert_eq!(on_demand.source("Pad"), None);
    assert_eq!(
        left_out(&on_demand),
        [
            ("None.ljos".to_owned(), link.clone()),
            ("Pad.ljos".to_owned(), link.clone()),
            ("Pad.qml".to_owned(), in_place),
            ("calc.js".to_owned(), link),
        ]
    );
}

/// What a project says it lacks is what its check goes by, not only what
/// its scripts run: a module they take types alone from is gone from what
/// runs (#1888).
#[test]
fn a_project_names_the_scripts_its_modules_take_types_alone_from() {
    let unread = |files: &[(&str, &str)]| {
        let mut project = ljos_compiler::Project::new(Runtime::new());
        for (path, text) in files {
            if path.ends_with(".d.ts") || path.ends_with(".d.mts") {
                project.add_declarations(path, *text);
            } else if project.add_file(path, *text).is_none() {
                project.add_script(path, *text);
            }
        }
        project.unread_scripts()
    };
    for text in [
        "import type { Entry } from \"./types.ts\";",
        "import { type Entry } from \"./types.ts\";",
        "import { Entry } from \"./types.ts\";",
        "import type * as T from \"./types.ts\";",
        "export type { Entry } from \"./types.ts\";",
        "export { type Entry } from \"./types.ts\";",
        "export type * from \"./types.ts\";",
    ] {
        for name in ["../lib/a.ts", "../lib/a.lts"] {
            let (scripts, declarations) = unread(&[(name, text)]);
            assert_eq!(scripts, ["../lib/types.ts"], "{name}: {text}");
            assert!(declarations.is_empty(), "{name}: {text}");
        }
        // The declarations of a JavaScript file take types from others too.
        let (scripts, _) = unread(&[("../lib/b.d.ts", text)]);
        assert_eq!(scripts, ["../lib/types.ts"], "b.d.ts: {text}");
    }

    // A module with Ljós's syntax in it still names what it imports.
    let matching = "import type { Kind } from \"./types.ts\"\n\
                    export function size(kind: Kind): number {\n  \
                    return match (kind) { when \"a\": 1; default: 2; }\n}\n";
    for name in ["../lib/a.lts", "../lib/a.ts"] {
        assert_eq!(unread(&[(name, matching)]).0, ["../lib/types.ts"], "{name}");
    }

    // A JavaScript file is wanted with the declarations beside it, and one
    // the project has already is still asked for the declarations it lacks.
    let file = ("Main.ljos", "import \"../lib/a.ts\" as Lib\nItem {}\n");
    let script = ("../lib/a.ts", "export { entry } from \"./b.js\";");
    assert_eq!(
        unread(&[file, script]),
        (vec!["../lib/b.js".into()], vec!["../lib/b.d.ts".into()])
    );
    let module = ("../lib/b.js", "export function entry() { return 1 }");
    let (scripts, declarations) = unread(&[file, script, module]);
    assert!(scripts.is_empty(), "{scripts:?}");
    assert_eq!(declarations, ["../lib/b.d.ts"]);

    // A classic script's `.import` lines name scripts, and what stands in
    // no import names none.
    let classic = ".import \"more.js\" as More\nfunction path() { return \"./no.js\" }\n";
    assert_eq!(unread(&[("../lib/s.js", classic)]).0, ["../lib/more.js"]);

    // What the Workers of a file run is a script the file names.
    let worker = "Item { Worker { module: \"../lib/w.ts\"; onMessage: (n) => n } }\n";
    assert_eq!(unread(&[("Main.ljos", worker)]).0, ["../lib/w.ts"]);
    // So is one after a script that only a typed file can hold: read as
    // QML's, the function does not parse, and what shares its last line is
    // lost with it.
    let after = "import Ljos.UI\nItem {\n    function f(): void {\n        let first = 1\n        as(first)!.toString()\n    } Worker { module: \"../lib/w.ts\" }\n}\n";
    assert_eq!(unread(&[("Main.ljos", after)]).0, ["../lib/w.ts"]);
}
