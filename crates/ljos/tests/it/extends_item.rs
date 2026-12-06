//! An application's visual type that extends the toolkit's `Item`: the
//! build checks the members of its own group as it does the type's, and
//! those of the toolkit's groups (`anchors`) as it does on `Item` itself.

use ljos::prelude::*;

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Example", name = "Panel", extends = Item, default = "data")]
pub struct Panel {
    #[ljos(base)]
    pub item: Item,
    #[ljos(notify)]
    pub title: Atom,
    #[ljos(group)]
    pub padding: Padding,
}

/// `Panel`'s `padding` group.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "PanelPadding", uncreatable)]
pub struct Padding {
    #[ljos(notify)]
    pub top: f64,
}

fn register(engine: &Engine) {
    engine.register_module(ljos::module!("Example" 1.0 => [Panel]));
}

const MAIN: &str = r#"
import QtQuick
import Example
Item {
    id: root
    width: 200
    height: 100
    property real seen: panel.width + panel.padding.top
    Panel {
        id: panel
        anchors.fill: parent
        anchors.margins: 10
        padding.top: 4
        title: "p"
    }
}
"#;

/// `main` as `Main.qml`, compiled against the type dump file the
/// application's test writes.
fn compile(main: &str) -> Result<Vec<u8>, String> {
    let dir = tempfile::tempdir().unwrap();
    let qml = dir.path().join("qml");
    std::fs::create_dir(&qml).unwrap();
    std::fs::write(qml.join("Main.qml"), main).unwrap();
    let types = dir.path().join("ljostypes.json");
    std::fs::write(&types, ljos::types::dump(register).to_json()).unwrap();
    let pack = dir.path().join("qml.pack");
    ljos::build::compile_dir_with_types(&qml, &types, &pack).map_err(|e| e.to_string())?;
    Ok(std::fs::read(pack).unwrap())
}

#[test]
fn a_type_extending_item_takes_anchors_and_its_own_group() {
    let pack = compile(MAIN).unwrap();
    let (engine, root) = ljos::App::new("Extends Item")
        .register(register)
        .source(ljos::MapSource::from_pack(&pack).unwrap())
        .root("Main")
        .build()
        .unwrap();
    // Anchors are laid out by a scene, which drawing the root makes.
    ljos::render::Picture::new(200, 100)
        .png(&engine, root)
        .unwrap();
    // 200 less the margins, and the padding.
    assert_eq!(engine.read_by_name(root, "seen").to_number(), 184.0);
}

#[test]
fn a_member_its_own_group_lacks_fails_the_build() {
    let err = compile(&MAIN.replace("padding.top:", "padding.tpo:")).unwrap_err();
    assert!(err.contains("`padding.tpo`"), "{err}");
}

#[test]
fn the_toolkits_groups_are_checked_as_on_item() {
    // `anchors` has no `margin`; Qt refuses to load either. Only Qt's
    // table says so: without it the build leaves both to the runtime.
    let item = "import QtQuick\nItem { Item { anchors.margin: 10 } }\n";
    let panel = MAIN.replace("anchors.margins:", "anchors.margin:");
    if !qt_types::test_has_qt_table("the_toolkits_groups_are_checked_as_on_item") {
        assert!(compile(item).is_ok());
        assert!(compile(&panel).is_ok());
        return;
    }
    let err = compile(item).unwrap_err();
    assert!(err.contains("margin"), "{err}");
    let err = compile(&panel).unwrap_err();
    assert!(err.contains("margin"), "{err}");
}
