//! A compiled function that calls a script and is called by one
//! (issue #1720).

use ljos::prelude::*;

/// The two colours of `Shades`, made with these switches, and how many
/// compiled runs threw or differed from the script's.
fn shades(aot: bool, check: bool) -> ([Value; 2], [u64; 2]) {
    let (engine, root) = ljos_facade_aot::app().root("Late").build().unwrap();
    // As an application its users change runs (`App::user_qml`): a script
    // calls every function through the host, where the compiled ones are.
    engine.set_reload_tracking(true);
    engine.set_aot(aot);
    engine.set_aot_check(check);
    engine
        .write_by_name(root, "wanted", Value::Bool(true))
        .unwrap();
    let colours = ["ink", "inked"].map(|name| engine.read_by_name(root, name));
    let stats = engine.aot_stats();
    (colours, [stats.thrown, stats.mismatches])
}

// `reach` cannot read a script's own array, which it finds out after it
// called `mix`: the script runs it instead, and the colour is there.
#[test]
fn a_compiled_function_a_script_hands_its_array_gives_the_scripts_colour() {
    let (script, _) = shades(false, false);
    assert_eq!(script[0], script[1]);
    assert_eq!(
        shades(true, true),
        (script.clone(), [0, 0]),
        "cross-checked"
    );
    assert_eq!(
        shades(true, false),
        (script, [0, 0]),
        "as a release runs it"
    );
}
