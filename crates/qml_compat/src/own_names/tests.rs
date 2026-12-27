use super::*;
use crate::{Held, Lowering, Outcome, Project, ProjectScript, Root, with_own_names};

/// What the project has: where it is found (a module, a directory as
/// imported, or `""` beside the file), and the name.
#[derive(Default)]
struct Has(Vec<(&'static str, &'static str, ProjectName)>);

fn file(name: &str) -> ProjectName {
    ProjectName::File(name.to_owned())
}

fn module(uri: &str) -> ProjectName {
    ProjectName::Module(uri.to_owned())
}

fn map_beside() -> Has {
    Has(vec![("", "Map", file("Map.qml"))])
}

impl Locals for Has {
    fn root(&self, _: &str) -> Option<Root> {
        None
    }

    fn project_name(&self, from: Option<Imported<'_>>, name: &str) -> Option<ProjectName> {
        let from = match from {
            Some(Imported::Module(at) | Imported::Dir(at)) => at,
            None => "",
        };
        (self.0.iter())
            .find(|(at, of, _)| *at == from && *of == name)
            .map(|(_, _, is)| is.clone())
    }
}

impl Locals for &Has {
    fn root(&self, name: &str) -> Option<Root> {
        (**self).root(name)
    }

    fn project_name(&self, from: Option<Imported<'_>>, name: &str) -> Option<ProjectName> {
        (**self).project_name(from, name)
    }
}

impl Project for Has {
    fn locals<'a>(&'a self, _: &'a str, _: &'a dyn Held) -> Box<dyn Locals + 'a> {
        Box::new(self)
    }

    fn module_files(&self, _: &str, _: &str) -> Vec<String> {
        Vec::new()
    }

    fn script(&self, _: &str, _: &str) -> Option<ProjectScript<'_>> {
        None
    }
}

/// `source`, in Ljós's API, for its `.ljos` file.
fn renamed(source: &str, has: &Has) -> Option<String> {
    with_own_names(source, source, has)
        .unwrap_or_else(|kept| panic!("{source} is kept: {kept}"))
        .map(|(text, _)| text)
}

fn why(source: &str, has: &Has) -> (String, usize) {
    match with_own_names(source, source, has) {
        Err(kept) => (kept.cause.to_string(), kept.at),
        Ok(named) => panic!("{source} is not kept: {named:?}"),
    }
}

#[test]
fn a_type_a_script_reads_has_one_name_all_through_the_file() {
    let source = "import Ljos.Ui\n\nItem {\n    property int kind: Map.Satellite\n    property Map shown: made\n    signal picked(map: Map)\n    component Big: Map { }\n    Map { id: made }\n    Map.Inner { }\n    function f(m: Map): bool { return m instanceof Map }\n}\n";
    let now = "import Ljos.Ui\nimport { Map as MapItem } from \"./Map.qml\"\n\nItem {\n    property int kind: MapItem.Satellite\n    property MapItem shown: made\n    signal picked(map: MapItem)\n    component Big: MapItem { }\n    MapItem { id: made }\n    MapItem.Inner { }\n    function f(m: MapItem): bool { return m instanceof MapItem }\n}\n";
    assert_eq!(renamed(source, &map_beside()).as_deref(), Some(now));
}

/// The file a `qmldir` lists for the type is imported by the name it has
/// itself.
#[test]
fn a_type_listed_under_another_name_than_its_file_s() {
    let source = "import Ljos.Ui\nimport \"kit\"\nItem { x: Map.N }\n";
    for (at, listed, path) in [
        ("", "parts/Tag.qml", "./parts/Tag.qml"),
        ("", "../Tag.ui.qml", "../Tag.ui.qml"),
        ("kit", "parts/Tag.qml", "./kit/parts/Tag.qml"),
    ] {
        let has = Has(vec![(at, "Map", file(listed))]);
        let now = format!(
            "import Ljos.Ui\nimport \"kit\"\nimport {{ Tag as MapItem }} from \"{path}\"\nItem {{ x: MapItem.N }}\n"
        );
        assert_eq!(renamed(source, &has), Some(now), "{path}");
    }
}

/// What a script reads that is not the project's type, and a type no
/// script reads, stay as they are.
#[test]
fn a_file_whose_scripts_read_no_such_type_stays() {
    for body in [
        "Map { }",
        "property Map shown: null",
        "function f() { const Map = 1; return Map }",
        "function f(Map) { return Map }",
        "signal picked(Map: string); onPicked: f(Map)",
        "function f(m: Map<string, number>) { return m.size }",
        "property int n: root.Map",
        "property var o: ({ Map: 1 })",
        "property var o: new Set()",
        "property string s: \"Map\"",
    ] {
        let source = format!("import Ljos.Ui\nItem {{ {body} }}\n");
        assert_eq!(renamed(&source, &map_beside()), None, "{body}");
    }
}

#[test]
fn each_way_a_script_reads_a_type_is_renamed() {
    for (body, now) in [
        (
            "property var o: ({ Map })",
            "property var o: ({ Map: MapItem })",
        ),
        (
            "property var o: ({ Map: Map })",
            "property var o: ({ Map: MapItem })",
        ),
        (
            "property var o: made as Map",
            "property var o: made as MapItem",
        ),
        ("onWidthChanged: f(Map)", "onWidthChanged: f(MapItem)"),
        (
            "function f() { { const Map = 1; } return Map }",
            "function f() { { const Map = 1; } return MapItem }",
        ),
        (
            "function f(m: Map<string, Map>) { }",
            "function f(m: Map<string, MapItem>) { }",
        ),
    ] {
        let source = format!("import Ljos.Ui\nItem {{ {body} }}\n");
        let now = format!(
            "import Ljos.Ui\nimport {{ Map as MapItem }} from \"./Map.qml\"\nItem {{ {now} }}\n"
        );
        assert_eq!(renamed(&source, &map_beside()), Some(now), "{body}");
    }
}

#[test]
fn a_directorys_type_is_imported_by_its_file() {
    for (dir, path) in [
        ("parts", "./parts/Map.ljos"),
        ("parts/", "./parts/Map.ljos"),
        ("./parts", "./parts/Map.ljos"),
        ("../parts", "../parts/Map.ljos"),
        (".", "./Map.ljos"),
        ("..", "../Map.ljos"),
        ("/ui", "/ui/Map.ljos"),
        ("qrc:/ui", "qrc:/ui/Map.ljos"),
    ] {
        let has = Has(vec![
            (dir, "Map", file("Map.ljos")),
            // The file beside is found after what an import has.
            ("", "Map", file("Map.qml")),
        ]);
        let source = format!("import Ljos.Ui\nimport \"{dir}\"\nItem {{ x: Map.N }}\n");
        let now = format!(
            "import Ljos.Ui\nimport \"{dir}\"\nimport {{ Map as MapItem }} from \"{path}\"\nItem {{ x: MapItem.N }}\n"
        );
        assert_eq!(renamed(&source, &has), Some(now), "{dir}");
    }
}

#[test]
fn a_modules_types_are_read_through_one_import_of_it() {
    let has = Has(vec![
        ("My.Shop", "Map", module("My.Shop")),
        ("My.Shop", "Set", module("My.Shop")),
    ]);
    assert_eq!(
        renamed(
            "import Ljos.Ui\nimport My.Shop\nItem { x: Map.N + Set.N; Map { } Other { } }\n",
            &has
        )
        .as_deref(),
        Some(
            "import Ljos.Ui\nimport My.Shop\nimport My.Shop as ShopTypes\nItem { x: ShopTypes.Map.N + ShopTypes.Set.N; ShopTypes.Map { } Other { } }\n"
        )
    );
    // A file of the module finds its types with no import of it.
    let own = Has(vec![("", "Map", module("My.Shop"))]);
    assert_eq!(
        renamed("import Ljos.Ui\nItem { x: Map.N }\n", &own).as_deref(),
        Some("import Ljos.Ui\nimport My.Shop as ShopTypes\nItem { x: ShopTypes.Map.N }\n")
    );
}

#[test]
fn the_last_import_that_has_the_type_gives_it() {
    let has = Has(vec![
        ("one", "Map", file("Map.qml")),
        ("two", "Map", file("Map.qml")),
        ("two", "Set", file("Set.qml")),
        ("one", "Object", file("Object.qml")),
    ]);
    let now = renamed(
        "import \"two\"\nimport \"one\"\nItem { x: Map.N + Set.N }\n",
        &has,
    )
    .expect("two types to name");
    assert!(
        now.contains("import { Map as MapItem } from \"./one/Map.qml\"\nimport { Set as SetItem } from \"./two/Set.qml\"\n"),
        "{now}"
    );
    // `Ljos.Core` has an `Object` of its own: a script reads the global.
    let source = "import \"one\"\nimport Ljos.Core\nItem { x: Object.N }\n";
    assert_eq!(renamed(source, &has), None);
    let source = "import Ljos.Core\nimport \"one\"\nItem { x: Object.N }\n";
    assert!(renamed(source, &has).is_some());
}

#[test]
fn a_name_the_file_or_the_project_has_is_not_taken() {
    let has = Has(vec![
        ("", "Map", file("Map.qml")),
        ("", "MapItem2", file("MapItem2.qml")),
    ]);
    let source = "import Ljos.Ui\nItem { x: Map.N; property int y: MapItem.N }\n";
    let now = renamed(source, &has).expect("a type to name");
    assert!(now.contains("{ Map as MapItem3 }"), "{now}");
    assert!(
        now.contains("x: MapItem3.N; property int y: MapItem.N"),
        "{now}"
    );
}

/// Of what an import gives bare, a name is not taken either: the two would
/// clash.
#[test]
fn a_name_an_import_gives_is_not_taken() {
    let has = Has(vec![
        ("", "Map", file("Map.qml")),
        ("Lib", "MapItem", module("Lib")),
        ("parts", "MapItem2", file("MapItem2.qml")),
        ("My.Shop", "Set", module("My.Shop")),
        ("My.Shop", "ShopTypes", module("My.Shop")),
    ]);
    for (import, name) in [
        ("import Lib", "MapItem2"),
        ("import \"parts\"", "MapItem"),
        ("import Lib\nimport \"parts\"", "MapItem3"),
        // Only `L.MapItem` is the module's.
        ("import Lib as L", "MapItem"),
    ] {
        let source = format!("import Ljos.Ui\n{import}\nItem {{ x: Map.N }}\n");
        let now = format!(
            "import Ljos.Ui\n{import}\nimport {{ Map as {name} }} from \"./Map.qml\"\nItem {{ x: {name}.N }}\n"
        );
        assert_eq!(renamed(&source, &has), Some(now), "{import}");
    }
    assert_eq!(
        renamed("import My.Shop\nItem { x: Set.N }\n", &has).as_deref(),
        Some("import My.Shop\nimport My.Shop as ShopTypes2\nItem { x: ShopTypes2.Set.N }\n")
    );
}

/// A script of the file's module comes after an import's type, and one the
/// `qmldir` beside the file lists before it.
#[test]
fn a_script_the_file_has_with_no_import_is_the_directorys_or_comes_last() {
    let source = "import Lib\nItem { x: Map.N }\n";
    let mut has = Has(vec![
        ("", "Map", ProjectName::Script),
        ("Lib", "Map", module("Lib")),
    ]);
    assert_eq!(
        renamed(source, &has).as_deref(),
        Some("import Lib\nimport Lib as LibTypes\nItem { x: LibTypes.Map.N }\n")
    );
    has.0.push((".", "Map", ProjectName::Script));
    assert_eq!(why(source, &has).1, source.find("Map").unwrap());
}

#[test]
fn the_import_keeps_the_lines_around_it() {
    for (source, now) in [
        (
            "import Ljos.Ui; Item { x: Map.N }\n",
            "import Ljos.Ui\nimport { Map as MapItem } from \"./Map.qml\"; Item { x: MapItem.N }\n",
        ),
        (
            "import Ljos.Ui; // the look\n\nItem { x: Map.N }\n",
            "import Ljos.Ui; // the look\nimport { Map as MapItem } from \"./Map.qml\"\n\nItem { x: MapItem.N }\n",
        ),
        (
            "import Ljos.Ui\r\nItem { x: Map.N }\r\n",
            "import Ljos.Ui\r\nimport { Map as MapItem } from \"./Map.qml\"\r\nItem { x: MapItem.N }\r\n",
        ),
        (
            "Item { x: Map.N }\n",
            "import { Map as MapItem } from \"./Map.qml\"\nItem { x: MapItem.N }\n",
        ),
    ] {
        assert_eq!(renamed(source, &map_beside()).as_deref(), Some(now));
    }
}

/// A name an import gives by name is the import's in a `.ljos` file too.
#[test]
fn a_name_imported_by_name_stays() {
    let source = "import Ljos.Ui\nimport { Map } from \"./Map.ljos\"\nItem { x: Map.N }\n";
    assert_eq!(renamed(source, &map_beside()), None);
}

#[test]
fn what_no_import_can_name_keeps_the_file() {
    let script = Has(vec![("", "Map", ProjectName::Script)]);
    let shop = Has(vec![
        ("Shop", "Map", ProjectName::Script),
        ("", "Map", file("Map.qml")),
    ]);
    for (source, has, what) in [
        (
            "import Ljos.Ui\nItem { x: Map.N; component Map: Item { } }\n",
            &map_beside(),
            "an inline component",
        ),
        (
            "import Ljos.Ui\nimport \"map.js\" as Map\nItem { x: Map.N }\n",
            &map_beside(),
            "the name of an import",
        ),
        (
            "import Ljos.Ui\nItem { x: Map.N }\n",
            &script,
            "a script a `qmldir` lists",
        ),
        (
            "import Ljos.Ui\nimport Shop\nItem { x: Map.N }\n",
            &shop,
            "a script a `qmldir` lists",
        ),
    ] {
        let (cause, at) = why(source, has);
        assert_eq!(
            cause,
            format!(
                "a script reads `Map`, which is {what} here and JavaScript's own in a `.ljos` file; give it another name first"
            )
        );
        assert_eq!(at, source.find("Map.N").unwrap(), "{source}");
    }
}

/// A name the pass took away with its import is read no more.
#[test]
fn a_name_the_made_text_does_not_read_keeps_no_file() {
    let source = "import Ljos.Ui\nimport QtQuick as Map\nItem { x: Map.Item.Top }\n";
    let made = "import Ljos.Ui\nItem { x: Item.Top }\n";
    assert_eq!(with_own_names(source, made, &map_beside()), Ok(None));
    assert!(with_own_names(source, source, &map_beside()).is_err());
    // Another it still reads keeps it, where the source has it.
    let source = "import Ljos.Ui\nimport QtQuick as Map\nItem { x: Map.Item.Top; y: Set.N; component Set: Item { } }\n";
    let made = "import Ljos.Ui\nItem { x: Item.Top; y: Set.N; component Set: Item { } }\n";
    let kept = with_own_names(source, made, &map_beside()).expect_err("an inline component");
    assert_eq!(kept.at, source.find("Set.N").unwrap());
}

fn lowered(mut lowering: Lowering, source: &str) -> Lowered {
    lowering.put("Main", source.to_owned());
    lowering.settle(&map_beside());
    match lowering.lowering("Main") {
        Some(Outcome::Lowered(lowered)) => lowered.clone(),
        other => panic!("{source} is not lowered: {other:?}"),
    }
}

/// The edits are of the file as written, and keep its lines; a project
/// that lowers the file as it loads it keeps it a `.qml` one, where the
/// name is the type's.
#[test]
fn a_file_is_lowered_with_the_name_only_for_its_ljos_file() {
    let source = "import QtQuick\nRectangle {\n    color: \"red\"\n    property int kind: Map.Satellite\n    Map { }\n}\n";
    let to_ljos = lowered(Lowering::to_ljos(), source);
    assert_eq!(splice(source, &to_ljos.changes), to_ljos.text);
    assert_eq!(
        to_ljos.text.lines().count(),
        source.lines().count(),
        "{}",
        to_ljos.text
    );
    for has in [
        "; import { Map as MapItem } from \"./Map.qml\"\n",
        "fill: \"red\"",
        "kind: MapItem.Satellite",
        "    MapItem { }",
    ] {
        assert!(to_ljos.text.contains(has), "{has}: {}", to_ljos.text);
    }
    let as_loaded = lowered(Lowering::new(), source);
    assert!(
        as_loaded.text.contains("kind: Map.Satellite"),
        "{}",
        as_loaded.text
    );
}

#[test]
fn a_module_of_qts_named_as_a_global_is_none_of_the_projects() {
    let source = "import QtQuick as Map\nMap.Item { property int corner: Map.Item.TopLeft }\n";
    let lowered = lowered(Lowering::to_ljos(), source);
    assert!(
        lowered.text.contains("corner: Item.TopLeft"),
        "{}",
        lowered.text
    );
}

#[test]
fn a_file_of_qts_that_reads_an_inline_component_so_is_kept() {
    let mut lowering = Lowering::to_ljos();
    let source = "import QtQuick\nItem {\n    x: Map.N\n    component Map: Item { }\n}\n";
    lowering.put("Main", source.to_owned());
    lowering.settle(&Has::default());
    let Some(Outcome::Kept(kept)) = lowering.lowering("Main") else {
        panic!("{:?}", lowering.lowering("Main"));
    };
    assert_eq!(kept.at, source.find("Map.N").unwrap());
    assert!(kept.cause.to_string().contains("an inline component"));
}
