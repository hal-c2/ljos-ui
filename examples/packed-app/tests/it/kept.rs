//! The kept set a linked program carries is the one its build wrote
//! beside its pack (§7 S9): `ljos update DIR --for <program>` reads it
//! out of the program's bytes, so it must survive the linker, which a
//! unit test of `modules.rs`'s text cannot show. It matters most for a
//! shaken program: `LJOS_APP_SHAKE=types cargo test -p
//! ljos_example_packed_app --release` checks one as the bundle links it.

use std::path::Path;

use ljos::update::{Installed, KEPT_FILE};

#[test]
fn the_linked_program_carries_the_kept_set_its_build_wrote() {
    let program = env!("CARGO_BIN_EXE_packed-app");
    let bytes = std::fs::read(program).expect("cargo built the program");
    let found = Installed::find(&bytes)
        .expect("the program's bytes carry a kept set")
        .expect("the kept set it carries reads");
    let beside = Path::new(env!("OUT_DIR")).join(KEPT_FILE);
    let written = std::fs::read_to_string(&beside).expect("the build wrote kept.json");
    let written = Installed::from_json(&written).expect("kept.json reads");
    assert_eq!(found, written);
}
