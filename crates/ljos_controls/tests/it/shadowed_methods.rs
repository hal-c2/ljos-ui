//! `features/language/shadowed-members.feature` shows what a property
//! declared under the name of a base's method does, on a few types. Here it
//! is held for every method of every type a file can create, so a method
//! added later cannot win over a file's own property.

use ljos_compiler::{Project, compile_file};
use ljos_engine::{Engine, MapSource, MemberIndex, MetaObject, ObjectId};

fn engine() -> Engine {
    let e = Engine::new();
    ljos_quick::register(&e);
    ljos_controls::register(&e);
    e
}

fn create(e: &Engine, source: &str) -> Result<ObjectId, String> {
    let mut project = Project::new(ljos_front::QtTypeOracle);
    project.add("Main", source);
    let compiled = compile_file(&project, "Main").map_err(|d| format!("{d:?}"))?;
    if compiled.has_errors() {
        return Err(format!("{:?}", compiled.diagnostics));
    }
    let mut files = MapSource::new();
    files.insert("Main", compiled.file);
    e.set_component_source(files);
    e.create_from_url("Main", None, Vec::new())
        .map_err(|err| err.to_string())
}

/// The methods a script finds on an object of the type, by name.
fn methods(meta: &MetaObject) -> Vec<String> {
    let mut names: Vec<String> = meta
        .methods
        .iter()
        .map(|method| method.name.to_string())
        .filter(|name| matches!(meta.member(name), Some(MemberIndex::Method(_))))
        // The language takes a member that starts with a capital for a type.
        .filter(|name| name.starts_with(|c: char| c.is_ascii_lowercase()))
        .collect();
    names.sort();
    names.dedup();
    names
}

#[test]
fn a_property_hides_every_method_of_every_type() {
    let e = engine();
    let mut held = 0;
    let mut wrong = Vec::new();
    for module in e.type_dump().modules {
        for ty in module
            .types
            .iter()
            .filter(|ty| ty.creatable && !ty.singleton)
        {
            // Qt: "Component objects cannot declare new properties".
            if ty.name == "Component" {
                continue;
            }
            let meta = e.lookup_type(&module.uri, &ty.name).expect("registered");
            let methods = methods(&meta);
            if methods.is_empty() {
                continue;
            }
            let head = format!("import {}\n{} {{\n    id: me\n", module.uri, ty.name);
            // What a file cannot create on its own (a delegate with a
            // required property) says nothing about its methods.
            let Ok(alone) = create(&e, &format!("{head}}}\n")) else {
                continue;
            };
            e.destroy_now(alone);

            let values: Vec<String> = (1..=methods.len()).map(|i| i.to_string()).collect();
            let declared: String = methods
                .iter()
                .zip(&values)
                .map(|(name, value)| format!("    property int {name}: {value}\n"))
                .collect();
            let bare = methods.join(", ");
            let through_id = format!("me.{}", methods.join(", me."));
            let source = format!(
                "{head}{declared}\
                 \x20   property string shadowBound: [{bare}].join()\n\
                 \x20   property string shadowBare\n\
                 \x20   property string shadowThroughId\n\
                 \x20   function shadowRead() {{\n\
                 \x20       shadowBare = [{bare}].join()\n\
                 \x20       shadowThroughId = [{through_id}].join()\n\
                 \x20   }}\n}}\n"
            );
            let named = format!("{}.{}", module.uri, ty.name);
            let made = match create(&e, &source) {
                Ok(made) => made,
                Err(error) => {
                    wrong.push(format!("{named}: {error}"));
                    continue;
                }
            };
            if let Err(error) = e.invoke_by_name(made, "shadowRead", &[]) {
                wrong.push(format!("{named}: {error}"));
            }
            let want = values.join(",");
            for read in ["shadowBound", "shadowBare", "shadowThroughId"] {
                let got = e.read_by_name(made, read).to_js_string();
                if got.as_str() != want {
                    wrong.push(format!("{named}: {read} of [{bare}] is {got}"));
                }
            }
            e.destroy_now(made);
            held += 1;
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    // Every item has `mapToItem`, so the types tried are most there are.
    assert!(held > 100, "only {held} types were tried");
}
