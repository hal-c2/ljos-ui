//! Highlighting from a program's side: the spans it gives an editor come
//! out as colours on the display list, a span with a font lays the text out
//! with it, and a highlighter is asked once for each text (ARCHITECTURE
//! §7.5). What the editor paints is read back, and so is how a stretch of
//! its rich text is set. What QML sees of it is in
//! `features/text-input/highlighting.feature`.

use crate::common;

use std::cell::Cell;
use std::rc::Rc;

use common::*;
use ljos_engine::{Color, Engine, ObjectId, Value};
use ljos_quick::text_input::{
    HighlightSpan, accept_text, char_formats, highlights, set_highlighter, set_highlights,
};
use ljos_quick::{QuickScene, to_rgba};
use ljos_render::{DrawOp, Paint, Rgba, kurbo};

const EDITORS: &str = r##"
import QtQuick
Item {
    width: 300; height: 200
    TextEdit {
        objectName: "edit"; width: 200; height: 80; text: "let one\nlet two"
        font.pixelSize: 14
    }
    TextInput {
        objectName: "secret"; y: 100; width: 200; height: 20
        echoMode: TextInput.Password; text: "hunter2"
    }
}
"##;

const RED: Color = Color::from_rgba8(0xff, 0, 0, 0xff);
const GREEN: Color = Color::from_rgba8(0, 0xff, 0, 0xff);

fn ready(e: &Engine) -> (ObjectId, QuickScene) {
    let root = load(e, EDITORS);
    let mut s = scene(e, root, 300.0, 200.0);
    frame(&mut s, e);
    (root, s)
}

fn ops(s: &QuickScene, item: ObjectId) -> Vec<DrawOp> {
    s.node_of(item)
        .and_then(|n| s.render_tree().node(n))
        .and_then(|n| n.content())
        .map(|list| list.ops().to_vec())
        .unwrap_or_default()
}

/// How many glyphs `item` paints in `color`.
fn glyphs(s: &QuickScene, item: ObjectId, color: Color) -> usize {
    ops(s, item)
        .iter()
        .map(|op| match op {
            DrawOp::Glyphs {
                run,
                paint: Paint::Solid(c),
                ..
            } if *c == to_rgba(color) => run.glyphs.len(),
            _ => 0,
        })
        .sum()
}

fn rects(s: &QuickScene, item: ObjectId) -> Vec<(kurbo::Rect, Rgba)> {
    ops(s, item)
        .iter()
        .filter_map(|op| match op {
            DrawOp::Rect {
                rect,
                fill: Paint::Solid(c),
                ..
            } => Some((*rect, *c)),
            _ => None,
        })
        .collect()
}

fn colored(range: std::ops::Range<usize>, color: Color) -> HighlightSpan {
    HighlightSpan {
        range,
        color: Some(color),
        ..HighlightSpan::default()
    }
}

#[test]
fn a_span_colours_the_glyphs_of_its_stretch_and_changes_nothing_else() {
    let e = engine();
    let (root, mut s) = ready(&e);
    let edit = find(&e, root, "edit");
    let all = glyphs(&s, edit, Color::BLACK);
    assert!(all >= 14, "{all} glyphs");
    let size = (
        num(&e, edit, "contentWidth"),
        num(&e, edit, "contentHeight"),
    );

    assert!(set_highlights(&e, edit, vec![colored(0..3, RED)]));
    assert!(s.needs_frame(), "new colours are painted");
    frame(&mut s, &e);
    assert_eq!(glyphs(&s, edit, RED), 3);
    assert_eq!(glyphs(&s, edit, Color::BLACK), all - 3);
    assert_eq!(
        size,
        (
            num(&e, edit, "contentWidth"),
            num(&e, edit, "contentHeight")
        )
    );
    assert_eq!(
        get(&e, edit, "text").to_js_string().as_str(),
        "let one\nlet two"
    );
    assert!(!get(&e, edit, "canUndo").to_boolean());
    // Painted once, and then nothing has work to do.
    assert!(!s.needs_frame());
    assert_eq!(e.next_timer_deadline(), None);

    assert!(set_highlights(&e, edit, Vec::new()));
    frame(&mut s, &e);
    assert_eq!(glyphs(&s, edit, RED), 0);
    assert_eq!(glyphs(&s, edit, Color::BLACK), all);
}

#[test]
fn a_selected_glyph_is_in_the_selection_colour_whatever_its_span() {
    let e = engine();
    let (root, mut s) = ready(&e);
    let edit = find(&e, root, "edit");
    set_highlights(&e, edit, vec![colored(0..3, RED)]);
    e.invoke_by_name(edit, "select", &[Value::Int(1), Value::Int(5)])
        .unwrap();
    frame(&mut s, &e);
    let Value::Color(selected) = get(&e, edit, "selectedTextColor") else {
        panic!("a colour");
    };
    assert_eq!(glyphs(&s, edit, selected), 4);
    assert_eq!(glyphs(&s, edit, RED), 1);
}

#[test]
fn a_background_is_behind_the_text_and_an_underline_below_it() {
    let e = engine();
    let (root, mut s) = ready(&e);
    let edit = find(&e, root, "edit");
    set_highlights(
        &e,
        edit,
        vec![HighlightSpan {
            // "let" of the second line.
            range: 8..11,
            color: None,
            background: Some(GREEN),
            underline: true,
            ..HighlightSpan::default()
        }],
    );
    frame(&mut s, &e);
    let rects = rects(&s, edit);
    let behind: Vec<_> = rects.iter().filter(|(_, c)| *c == to_rgba(GREEN)).collect();
    assert_eq!(behind.len(), 1, "{rects:?}");
    let r = behind[0].0;
    assert_eq!((r.x0, r.y0, r.height()), (0.0, 16.0, 16.0));
    let under: Vec<_> = rects
        .iter()
        .filter(|(r, c)| *c == to_rgba(Color::BLACK) && r.height() == 1.0)
        .collect();
    assert_eq!(under.len(), 1, "{rects:?}");
    assert_eq!((under[0].0.x0, under[0].0.x1), (r.x0, r.x1));
    assert!(under[0].0.y0 > 16.0 + 12.0 && under[0].0.y0 < 32.0);
    // The background comes first, so the text is on it.
    let ops = ops(&s, edit);
    let first_glyphs = ops
        .iter()
        .position(|op| matches!(op, DrawOp::Glyphs { .. }))
        .expect("text");
    let background = ops
        .iter()
        .position(
            |op| matches!(op, DrawOp::Rect { fill: Paint::Solid(c), .. } if *c == to_rgba(GREEN)),
        )
        .expect("the background");
    assert!(background < first_glyphs);
}

/// The faces `item`'s glyphs are set in, and whether a run is struck out.
/// A face drawn slanted (an italic the fonts do not have) counts as one of
/// its own.
fn faces(s: &QuickScene, item: ObjectId) -> (Vec<(u64, bool)>, bool) {
    let (mut faces, mut struck) = (Vec::new(), false);
    for op in ops(s, item) {
        if let DrawOp::Glyphs {
            run, decorations, ..
        } = op
        {
            let face = (run.font.data.id(), run.skew != 0.0);
            if !faces.contains(&face) {
                faces.push(face);
            }
            struck |= decorations.strike_through.is_some();
        }
    }
    (faces, struck)
}

#[test]
fn a_span_with_a_font_lays_the_text_out_with_it() {
    let e = engine();
    let (root, mut s) = ready(&e);
    let edit = find(&e, root, "edit");
    let width = num(&e, edit, "contentWidth");
    assert_eq!(faces(&s, edit).0.len(), 1);

    let bold = HighlightSpan {
        // "let one", the wider line.
        range: 0..7,
        weight: Some(700),
        ..HighlightSpan::default()
    };
    assert!(set_highlights(&e, edit, vec![bold.clone()]));
    frame(&mut s, &e);
    assert!(num(&e, edit, "contentWidth") > width, "bold is wider");
    assert_eq!(faces(&s, edit).0.len(), 2, "a bold face for the span");
    // The cursor finds the characters where they are now.
    let end = e
        .invoke_by_name(edit, "positionToRectangle", &[Value::Int(7)])
        .unwrap();
    let Value::Rect(end) = end else {
        panic!("a rectangle: {end:?}");
    };
    assert!(
        (end.x - num(&e, edit, "contentWidth")).abs() < 1.0,
        "{end:?}"
    );

    let italic = HighlightSpan {
        range: 8..11,
        italic: true,
        strikeout: true,
        family: Some("Sans Serif".into()),
        ..HighlightSpan::default()
    };
    set_highlights(&e, edit, vec![bold, italic]);
    frame(&mut s, &e);
    let (set_in, struck) = faces(&s, edit);
    assert!(struck);
    assert_eq!(set_in.len(), 3, "and an italic one");

    assert!(set_highlights(&e, edit, Vec::new()));
    frame(&mut s, &e);
    assert_eq!(num(&e, edit, "contentWidth"), width);
    assert_eq!(faces(&s, edit).0.len(), 1);
    assert!(!faces(&s, edit).1);
}

#[test]
fn a_highlighter_can_ask_for_bold() {
    let e = engine();
    let (root, mut s) = ready(&e);
    let edit = find(&e, root, "edit");
    let width = num(&e, edit, "contentWidth");
    assert!(set_highlighter(
        &e,
        edit,
        Some(Box::new(|text: &str| {
            text.match_indices("one")
                .map(|(at, word)| HighlightSpan {
                    range: at..at + word.len(),
                    weight: Some(700),
                    ..HighlightSpan::default()
                })
                .collect()
        })),
    ));
    frame(&mut s, &e);
    let bold = num(&e, edit, "contentWidth");
    assert!(bold > width, "{bold} > {width}");
    // A new text is highlighted and laid out again.
    e.invoke_by_name(edit, "insert", &[Value::Int(0), Value::from("one ")])
        .unwrap();
    frame(&mut s, &e);
    assert_eq!(highlights(&e, edit).unwrap().len(), 2);
    assert!(set_highlighter(&e, edit, None));
    frame(&mut s, &e);
    assert!(highlights(&e, edit).unwrap().is_empty());
    assert_eq!(faces(&s, edit).0.len(), 1);
}

#[test]
fn a_highlighter_is_asked_once_for_each_text() {
    let e = engine();
    let (root, mut s) = ready(&e);
    let edit = find(&e, root, "edit");
    let asked = Rc::new(Cell::new(0));
    let count = Rc::clone(&asked);
    assert!(set_highlighter(
        &e,
        edit,
        Some(Box::new(move |text: &str| {
            count.set(count.get() + 1);
            text.match_indices("let")
                .map(|(at, word)| colored(at..at + word.len(), RED))
                .collect()
        })),
    ));
    frame(&mut s, &e);
    assert_eq!(asked.get(), 1);
    assert_eq!(glyphs(&s, edit, RED), 6);

    // What changes the picture and not the text asks nothing.
    e.invoke_by_name(edit, "select", &[Value::Int(0), Value::Int(1)])
        .unwrap();
    frame(&mut s, &e);
    e.invoke_by_name(edit, "deselect", &[]).unwrap();
    set(&e, edit, "width", Value::Real(120.0));
    frame(&mut s, &e);
    assert_eq!(asked.get(), 1);

    e.invoke_by_name(edit, "insert", &[Value::Int(0), Value::from("let x\n")])
        .unwrap();
    frame(&mut s, &e);
    assert_eq!(asked.get(), 2);
    assert_eq!(glyphs(&s, edit, RED), 9);
    assert!(accept_text(&e, edit, "y"));
    assert!(accept_text(&e, edit, "z"));
    frame(&mut s, &e);
    // Once for each text, and not again for the picture.
    assert_eq!(asked.get(), 4);
    assert_eq!(
        highlights(&e, edit)
            .unwrap()
            .iter()
            .map(|s| s.range.clone())
            .collect::<Vec<_>>(),
        // The cursor was after the first letter of what is now the
        // second line, so that "let" is no word any more.
        vec![0..3, 16..19]
    );

    assert!(set_highlighter(&e, edit, None));
    frame(&mut s, &e);
    assert_eq!(asked.get(), 4);
    assert_eq!(glyphs(&s, edit, RED), 0);
    assert!(highlights(&e, edit).unwrap().is_empty());
}

#[test]
fn the_document_of_a_text_edit_is_a_handle_to_its_highlighting() {
    let e = engine();
    let (root, mut s) = ready(&e);
    let edit = find(&e, root, "edit");
    let Value::Object(doc) = get(&e, edit, "textDocument") else {
        panic!("a TextEdit has a document");
    };
    assert!(set_highlights(&e, doc, vec![colored(4..7, RED)]));
    frame(&mut s, &e);
    assert_eq!(glyphs(&s, edit, RED), 3);
    assert_eq!(highlights(&e, edit), highlights(&e, doc));
    assert!(highlights(&e, edit).is_some());
    // An item that is no editor takes no spans.
    assert!(!set_highlights(&e, root, vec![colored(0..1, RED)]));
    assert!(highlights(&e, root).is_none());
}

#[test]
fn spans_that_overlap_or_reach_past_the_text_are_painted_where_they_can_be() {
    let e = engine();
    let (root, mut s) = ready(&e);
    let edit = find(&e, root, "edit");
    let all = glyphs(&s, edit, Color::BLACK);
    set_highlights(
        &e,
        edit,
        vec![
            colored(0..7, RED),
            colored(4..7, GREEN),
            colored(12..4000, GREEN),
            // A stretch that ends before it starts.
            colored(std::ops::Range { start: 9, end: 2 }, RED),
        ],
    );
    frame(&mut s, &e);
    assert_eq!(glyphs(&s, edit, RED), 4);
    // "one" and "two".
    assert_eq!(glyphs(&s, edit, GREEN), 6);
    assert_eq!(glyphs(&s, edit, Color::BLACK), all - 10);
    // Read back as painted: merged, and cut to the text's 15 bytes.
    assert_eq!(
        highlights(&e, edit).unwrap().to_vec(),
        vec![
            colored(0..4, RED),
            colored(4..7, GREEN),
            colored(12..15, GREEN),
        ]
    );
}

#[test]
fn a_field_that_hides_its_text_is_not_painted_in_spans() {
    let e = engine();
    let (root, mut s) = ready(&e);
    let secret = find(&e, root, "secret");
    let masks = glyphs(&s, secret, Color::BLACK);
    assert_eq!(masks, 7);
    // The spans count bytes of the text, and what is shown is not the text.
    assert!(set_highlights(&e, secret, vec![colored(0..3, RED)]));
    frame(&mut s, &e);
    assert_eq!(glyphs(&s, secret, RED), 0);
    assert_eq!(glyphs(&s, secret, Color::BLACK), masks);
    // What is read back is what is painted: nothing.
    assert_eq!(highlights(&e, secret).unwrap().len(), 0);
}

const RICH: &str = r##"
import QtQuick
Item {
    width: 300; height: 200
    TextEdit {
        objectName: "rich"; width: 300; textFormat: TextEdit.RichText
        font.pixelSize: 14; color: "#000080"
        text: "<b>bold</b> plain <a href=\"https://example.com/\">link</a> <span style=\"color:#ff0000; background-color:#00ff00\">red</span>"
    }
    TextEdit { objectName: "plain"; text: "plain"; font.pixelSize: 14 }
}
"##;

#[test]
fn how_a_stretch_of_rich_text_is_set_is_read_back() {
    let e = engine();
    let root = load(&e, RICH);
    let rich = find(&e, root, "rich");
    // "bold plain link red"
    let all = char_formats(&e, rich, 0..usize::MAX).unwrap();
    let at = |byte: usize| {
        all.iter()
            .find(|s| s.range.contains(&byte))
            .unwrap_or_else(|| panic!("{byte} is in a span: {all:?}"))
    };
    assert_eq!(all.first().unwrap().range.start, 0);
    assert_eq!(all.last().unwrap().range.end, 19);
    assert!(all.windows(2).all(|w| w[0].range.end == w[1].range.start));

    assert_eq!(at(0).range, 0..4);
    assert_eq!(at(0).font.weight, 700);
    assert_eq!(at(0).font.pixel_size, 14);
    assert_eq!(at(5).font.weight, 400);
    // The editor's colour where the document gives none.
    assert_eq!(at(5).color, Color::from_rgba8(0, 0, 0x80, 0xff));
    assert_eq!(at(11).link.as_deref(), Some("https://example.com/"));
    assert_eq!(at(11).range, 11..15);
    assert_eq!(at(5).link, None);
    assert_eq!(at(16).range, 16..19);
    assert_eq!(at(16).color, RED);
    assert_eq!(at(16).background, Some(GREEN));
    assert_eq!(at(5).background, None);

    // One character, and a stretch that starts inside a run.
    let one = char_formats(&e, rich, 1..2).unwrap();
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].range, 1..2);
    assert_eq!(one[0].font.weight, 700);
    let over = char_formats(&e, rich, 2..6).unwrap();
    assert_eq!(
        over.iter().map(|s| s.range.clone()).collect::<Vec<_>>(),
        vec![2..4, 4..6]
    );
    assert!(char_formats(&e, rich, 3..3).unwrap().is_empty());

    // A format a program gives is read back at once.
    e.invoke_by_name(rich, "select", &[Value::Int(5), Value::Int(10)])
        .unwrap();
    let Value::Object(selection) = get(&e, rich, "cursorSelection") else {
        panic!("a TextEdit has a cursorSelection");
    };
    let Value::Font(font) = get(&e, selection, "font") else {
        panic!("the selection has a font");
    };
    let mut italic = (*font).clone();
    italic.italic = true;
    set(&e, selection, "font", Value::Font(italic.into()));
    let after = char_formats(&e, rich, 5..10).unwrap();
    assert_eq!(after.len(), 1);
    assert!(after[0].font.italic);
}

#[test]
fn plain_text_is_set_in_the_editors_font_and_colour() {
    let e = engine();
    let root = load(&e, RICH);
    let plain = find(&e, root, "plain");
    let all = char_formats(&e, plain, 0..400).unwrap();
    assert_eq!(all.len(), 1);
    // Cut to the text.
    assert_eq!(all[0].range, 0..5);
    assert_eq!(all[0].font.pixel_size, 14);
    assert_eq!(all[0].color, Color::BLACK);
    let Value::Object(doc) = get(&e, plain, "textDocument") else {
        panic!("a TextEdit has a document");
    };
    assert_eq!(char_formats(&e, doc, 0..5), Some(all));
    assert_eq!(char_formats(&e, root, 0..5), None);
}
