//! How the cost of building a tree grows with the number of children.
//! Adding a child must not depend on how many the parent already has
//! (creating n delegates is then linear). What holds it to that counts
//! bytes and not time: `a_child_costs_the_same_however_many_its_parent_has`
//! in `tests/budget.rs`.
//!
//! Ignored by default:
//!
//! `cargo test --release -p ljos_quick --test it -- children_bench:: --ignored --nocapture`

use crate::common;

use std::time::Instant;

use common::*;

/// A Column of a Repeater with `rows` rows (an integer model, so the model
/// itself costs nothing).
fn column_of(rows: usize) -> String {
    format!(
        r##"import QtQuick
Column {{
  Repeater {{
    objectName: "rep"; model: {rows}
    Rectangle {{
      width: 100 + index; height: 20; color: index % 2 ? "#eeeeee" : "#ffffff"
      property int row: index
    }}
  }}
}}
"##
    )
}

fn create_ms(rows: usize) -> f64 {
    let e = engine();
    compile(&e, &[("Main", &column_of(rows))]);
    let t = Instant::now();
    let root = e.create_from_url("Main", None, Vec::new()).unwrap();
    let ms = t.elapsed().as_secs_f64() * 1e3;
    assert_eq!(list(&e, root, "children").len(), rows + 1);
    ms
}

#[test]
#[ignore]
fn bench_repeater_10000_rows() {
    // Warm the allocator and the type tables.
    create_ms(100);
    for rows in [1_000, 10_000] {
        let ms = create_ms(rows);
        println!(
            "Repeater over {rows} rows: {ms:.1} ms to create ({:.1} us per delegate)",
            ms * 1e3 / rows as f64
        );
    }
}
