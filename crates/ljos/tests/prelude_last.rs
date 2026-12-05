//! A `.ljos` file's prelude is looked in after the modules it imports
//! (docs/DIALECT.md §4.24), at run time as in the checker. A program's own
//! module here has a `Pages`, the name of `Ljos.Layout`'s face of
//! `StackLayout`: the file that imports the module means the module's.

use ljos::prelude::*;

#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "Deck",
    name = "Pages",
    extends = Item,
    default = "data",
    attached = Slot
)]
pub struct Pages {
    #[ljos(base)]
    pub item: Item,
    #[ljos(notify)]
    pub count: i32,
}

/// What `Pages` attaches to an object.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "DeckSlot")]
pub struct Slot {
    #[ljos(notify)]
    pub slot: i32,
}

fn register(engine: &Engine) {
    engine.register_module(ljos::module!("Deck" 1.0 => [Pages]));
}

/// `main` as `Main.ljos`, compiled against the engine's natives and made.
fn run(main: &str) -> (Engine, ObjectId) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Main.ljos"), main).unwrap();
    let engine = ljos::engine();
    register(&engine);
    let source = ljos::dev::compile(dir.path(), Some(&engine), ljos::dev::OnError::Fail)
        .unwrap_or_else(|e| panic!("{e}"));
    let root = ljos::create_root(&engine, source, "Main").unwrap_or_else(|e| panic!("{e}"));
    (engine, root)
}

fn warnings(engine: &Engine) -> Vec<String> {
    engine
        .take_log()
        .into_iter()
        .filter(|e| e.level >= LogLevel::Warning)
        .map(|e| e.message)
        .collect()
}

#[test]
fn a_property_typed_by_an_imported_name_holds_the_imported_type() {
    let (engine, root) = run(r#"import Deck
Item {
    property Pages deck: Pages { count: 3 }
    property int seen: deck.count
}
"#);
    let log = warnings(&engine);
    assert_eq!(
        engine.read_by_name(root, "seen").to_number(),
        3.0,
        "{log:?}"
    );
    assert!(log.is_empty(), "{log:?}");
}

#[test]
fn an_attached_name_is_the_imported_types() {
    let (engine, root) = run(r#"import Deck
Item {
    Pages.slot: 2
    property int mine: Pages.slot
}
"#);
    let log = warnings(&engine);
    assert_eq!(
        engine.read_by_name(root, "mine").to_number(),
        2.0,
        "{log:?}"
    );
    assert!(log.is_empty(), "{log:?}");
}
