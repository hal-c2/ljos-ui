//! `TextEdit.cursorSelection` (doc.qt.io, `qml-qtquick-textselection.html`):
//! the selection, or the cursor without one, as something a toolbar reads
//! and writes. Reading gives the format there; writing `font`, `color` or
//! `alignment` formats the selected text (or, for `alignment`, its
//! paragraphs) as one step of the history, and writing `text` replaces the
//! selection.
//!
//! A font given without a selection is the format of what is typed next at
//! the cursor. In plain text there are no formats: what is read is the
//! editor's own font and colour, and writing them does nothing.
//!
//! A program reads the formats of any stretch, not only the selection's,
//! with [`char_formats`]: what Qt reads in C++ from the `QTextDocument`
//! behind `textDocument`.

use std::ops::Range;
use std::sync::Arc;

use ljos_engine::{Atom, Color, Engine, EngineError, Font, LjosObject, ObjectId, Value};
use ljos_text::rich::{BlockFormat, CharFormat, HAlign, RichText};

use super::base::{EditKind, SharedState, TextEditor, check, publish, state_of};
use super::edit::TextEdit;
use super::ops::{self, How};
use super::rich::{color_name, color_of, font_of, format_step};
use crate::enums::align;
use crate::item::is_unset;
use crate::text::{editor_css_color, text_style};

/// What `cursorSelection` of a `TextEdit` is. Qt lets QML make one, so
/// Ljós does too; one that no editor made selects nothing, and what is
/// written to it stays there.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "TextSelection")]
pub struct TextSelection {
    #[ljos(notify)]
    pub text: Atom,
    #[ljos(notify)]
    pub font: Font,
    #[ljos(notify)]
    pub color: Color,
    #[ljos(notify, flags = "Qt.Alignment")]
    pub alignment: i32,
}

/// What the selection last showed, so that writing it is not taken for a
/// program's write.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shown {
    text: String,
    font: Font,
    color: Color,
    alignment: i32,
}

fn to_align(a: Option<HAlign>) -> i32 {
    match a {
        Some(HAlign::Right) => align::RIGHT,
        Some(HAlign::Center) => align::H_CENTER,
        Some(HAlign::Justify) => align::JUSTIFY,
        _ => align::LEFT,
    }
}

fn from_align(a: i32) -> HAlign {
    if a & align::RIGHT != 0 {
        HAlign::Right
    } else if a & align::H_CENTER != 0 {
        HAlign::Center
    } else if a & align::JUSTIFY != 0 {
        HAlign::Justify
    } else {
        HAlign::Left
    }
}

/// The editor's font as a run of format `f` has it.
fn font_with(base: &Font, f: &CharFormat) -> Font {
    let mut font = base.clone();
    let i = &f.inline;
    if i.bold {
        font.weight = 700;
    }
    font.italic |= i.italic;
    font.underline |= i.underline;
    font.strikeout |= i.strike;
    if let Some(family) = &i.family {
        // A run that names its families names those alone, as a style
        // span does.
        match &i.fallback_families {
            Some(rest) => {
                let names: Vec<Atom> = std::iter::once(family)
                    .chain(rest.iter())
                    .map(|n| Atom::from(&**n))
                    .collect();
                font.set_families(&names);
            }
            None => font.set_family(Atom::from(&**family)),
        }
    }
    let base_px = text_style(base).pixel_size;
    let px = i.pixel_size.unwrap_or(base_px) * i.scale;
    if (px - base_px).abs() > 0.01 {
        font.pixel_size = px.round() as i32;
        font.point_size = -1.0;
    }
    font
}

/// The format the selection reads as: the cursor's, whichever end of the
/// selection it is at, as in Qt 6.11; without a selection what would be
/// typed at the cursor.
fn format_here(s: &super::base::State) -> Option<Arc<CharFormat>> {
    let r = s.rich.as_ref()?;
    let at = s.model.cursor_byte();
    Some(match &r.typing {
        Some((typed, f)) if *typed == at && !s.model.has_selection() => Arc::clone(f),
        _ => r.doc.cursor_format(at),
    })
}

/// The editor's own colour (untracked).
fn color_of_editor(engine: &Engine, obj: ObjectId) -> Color {
    match engine.untrack(|| engine.read(obj, TextEditor::COLOR.index)) {
        Value::Color(c) => c,
        _ => Color::BLACK,
    }
}

/// How a stretch of an editor's text is set.
#[derive(Clone, Debug, PartialEq)]
pub struct CharFormatSpan {
    /// Bytes of the text (UTF-8), as a [`super::HighlightSpan`] counts
    /// them.
    pub range: Range<usize>,
    /// The editor's font as the stretch has it, which `cursorSelection.font`
    /// reads: weight, italics, lines, family and size.
    pub font: Font,
    /// The colour of the text: the editor's where the document gives none.
    pub color: Color,
    /// The colour behind the text, when the document gives one.
    pub background: Option<Color>,
    /// The address of the link the stretch belongs to.
    pub link: Option<Arc<str>>,
}

impl CharFormatSpan {
    fn looks_like(&self, other: &Self) -> bool {
        self.font == other.font
            && self.color == other.color
            && self.background == other.background
            && self.link == other.link
    }
}

/// The formats the bytes `range` of an editor's text are set in, in the
/// order of the text: neighbours set alike are one span, and together they
/// cover the range, cut to the text. One character's format is that of
/// `byte..byte + 1`. Plain text has no formats of its own: it reads as one
/// span in the editor's font and colour, as `cursorSelection` reads it.
/// Highlighting is not a format; [`super::highlights`] reads it. `item` is
/// a `TextEdit`, a `TextInput`, a type derived from one, or the
/// `textDocument` of a `TextEdit`; `None` for anything else.
pub fn char_formats(
    engine: &Engine,
    item: ObjectId,
    range: Range<usize>,
) -> Option<Vec<CharFormatSpan>> {
    let (edit, _) = super::highlight::editor_of(engine, item)?;
    let st = ops::ready(engine, edit)?;
    let base_font = font_of(engine, edit);
    let base_color = color_of_editor(engine, edit);
    let s = st.borrow();
    let text = s.model.text();
    let range = range.start.min(text.len())..range.end.min(text.len());
    if range.is_empty() {
        return Some(Vec::new());
    }
    let Some(r) = s.rich.as_ref().filter(|r| r.doc.text() == text) else {
        return Some(vec![CharFormatSpan {
            range,
            font: (*base_font).clone(),
            color: base_color,
            background: None,
            link: None,
        }]);
    };
    let mut out: Vec<CharFormatSpan> = Vec::new();
    for (run, f) in r.doc.runs() {
        let (start, end) = (run.start.max(range.start), run.end.min(range.end));
        if start >= end {
            continue;
        }
        let span = CharFormatSpan {
            range: start..end,
            font: font_with(&base_font, f),
            color: color_of(f).unwrap_or(base_color),
            background: f
                .inline
                .background
                .as_deref()
                .and_then(editor_css_color)
                .filter(|c| c.a != 0),
            link: f.inline.link.clone(),
        };
        match out.last_mut() {
            Some(last) if last.range.end == start && last.looks_like(&span) => {
                last.range.end = end;
            }
            _ => out.push(span),
        }
    }
    Some(out)
}

fn current(engine: &Engine, obj: ObjectId, st: &SharedState) -> Shown {
    let base_font = font_of(engine, obj);
    let base_color = color_of_editor(engine, obj);
    let s = st.borrow();
    let selected = s.model.selected_text();
    let Some(r) = s.rich.as_ref() else {
        return Shown {
            text: selected.to_owned(),
            font: (*base_font).clone(),
            color: base_color,
            alignment: align::LEFT,
        };
    };
    let f = format_here(&s).unwrap_or_default();
    let at = s.model.selection_bytes().start;
    let block = r
        .doc
        .blocks()
        .get(r.doc.block_index(at))
        .and_then(|b| b.align);
    Shown {
        text: super::cells::selected_text(&s),
        font: font_with(&base_font, &f),
        color: color_of(&f).unwrap_or(base_color),
        alignment: to_align(block),
    }
}

/// Writes what the selection is now to `cursorSelection`.
pub(crate) fn sync(engine: &Engine, obj: ObjectId, st: &SharedState) {
    let Some(sel) = st.borrow().selection.filter(|o| engine.is_alive(*o)) else {
        return;
    };
    let now = current(engine, obj, st);
    if st.borrow().selection_shown.as_ref() == Some(&now) {
        return;
    }
    st.borrow_mut().selection_shown = Some(now.clone());
    let r = engine.batch(|| -> Result<(), EngineError> {
        let put = |p: ljos_engine::PropIndex, v: Value| -> Result<(), EngineError> {
            let old = engine.untrack(|| engine.read(sel, p));
            if old.change_equals(&v) {
                return Ok(());
            }
            engine.write_derived(sel, p, v)
        };
        put(TextSelection::TEXT.index, Value::from(now.text.as_str()))?;
        put(TextSelection::FONT.index, Value::Font(Arc::new(now.font)))?;
        put(TextSelection::COLOR.index, Value::Color(now.color))?;
        put(TextSelection::ALIGNMENT.index, Value::Int(now.alignment))
    });
    check(engine, "cursorSelection", r);
}

/// What the file of a `TextEdit` gave `cursorSelection`, for a text that is
/// not there before the `TextEdit` completes.
#[derive(Debug)]
pub(crate) struct Given {
    text: String,
    font: Font,
    color: Option<Color>,
    alignment: Option<i32>,
}

/// Reads what the file gave the `cursorSelection` of a `TextEdit` that
/// completes. `None`: nothing was given.
pub(crate) fn given(engine: &Engine, st: &SharedState) -> Option<Given> {
    let sel = st.borrow().selection?;
    let read = |p: ljos_engine::PropIndex| {
        (!is_unset(engine, sel, p)).then(|| engine.untrack(|| engine.read(sel, p)))
    };
    let given = Given {
        text: read(TextSelection::TEXT.index)
            .map(|v| v.to_js_string().as_str().to_owned())
            .unwrap_or_default(),
        font: match read(TextSelection::FONT.index) {
            Some(Value::Font(f)) => (*f).clone(),
            _ => Font::default(),
        },
        color: match read(TextSelection::COLOR.index) {
            Some(Value::Color(c)) => Some(c),
            _ => None,
        },
        alignment: read(TextSelection::ALIGNMENT.index).map(|v| v.to_number() as i32),
    };
    // Qt: the formats of the characters are those of the text put in with
    // them; without one, only the paragraph's alignment is left of them.
    (!given.text.is_empty() || given.alignment.is_some()).then_some(given)
}

/// `font` with what `given`, which the file wrote member by member, says
/// other than a font nobody wrote to.
fn font_given(font: &Font, given: &Font) -> Font {
    let none = Font::default();
    let mut font = font.clone();
    if given.family_list() != none.family_list() {
        font.family = given.family.clone();
        font.rare = given.rare.clone();
    }
    if (given.pixel_size, given.point_size) != (none.pixel_size, none.point_size) {
        font.pixel_size = given.pixel_size;
        font.point_size = given.point_size;
    }
    if given.weight != none.weight {
        font.weight = given.weight;
    }
    font.italic |= given.italic;
    font.underline |= given.underline;
    font.strikeout |= given.strikeout;
    font
}

/// Does to a completed `TextEdit` without a text of its own what its file
/// gave `cursorSelection`.
pub(crate) fn apply(engine: &Engine, edit: ObjectId, given: Given) {
    if let Some(a) = given.alignment {
        align(engine, edit, a);
    }
    if given.text.is_empty() {
        return;
    }
    set_font(
        engine,
        edit,
        &font_given(&font_of(engine, edit), &given.font),
    );
    if let (Some(c), Some(st)) = (given.color, state_of(engine, edit)) {
        let mut s = st.borrow_mut();
        let here = format_here(&s);
        let at = s.model.cursor_byte();
        if let (Some(r), Some(here)) = (s.rich.as_mut(), here) {
            let mut f = (*here).clone();
            f.inline.color = Some(color_name(c));
            r.typing = Some((at, Arc::new(f)));
        }
    }
    replace(engine, edit, &given.text);
}

/// `cursorSelection.alignment = ...`: the selected paragraphs aligned so.
fn align(engine: &Engine, edit: ObjectId, alignment: i32) {
    let h = from_align(alignment);
    format(engine, edit, move |doc, range| {
        doc.set_block_format(range, |b| BlockFormat {
            align: Some(h),
            ..b.clone()
        });
    });
}

/// `cursorSelection.text = ...`: `text` in the place of what is selected.
fn replace(engine: &Engine, edit: ObjectId, text: &str) {
    let how = How {
        kind: EditKind::Other,
        user: false,
        emits: false,
        start: None,
        end: None,
        anywhere: false,
    };
    // A paragraph separator written back is a paragraph again.
    let text = text.replace('\u{2029}', "\n");
    ops::edit(engine, edit, how, |m| m.replace_selection(&text));
}

/// Makes `cursorSelection` of a `TextEdit`, unless it has one: when the
/// `TextEdit` completes, or before, when its file gives it a member.
pub(crate) fn ensure(engine: &Engine, edit: ObjectId, st: &SharedState) -> Result<(), EngineError> {
    if st.borrow().selection.is_some() {
        return Ok(());
    }
    let sel = engine.create_native_incomplete(
        TextSelection {
            alignment: align::LEFT,
            ..TextSelection::default()
        },
        Some(edit),
    )?;
    st.borrow_mut().selection = Some(sel);
    engine.set_internal(edit, TextEdit::CURSOR_SELECTION, Some(sel))?;

    // A write of the program's, not one of `sync`: it differs from what
    // was shown.
    let written = move |e: &Engine, pick: fn(&Shown, &Value) -> bool, v: &Value| {
        // What the file gave waits for the editor to complete ([`given`]).
        let st = state_of(e, edit).filter(|st| st.borrow().initialised)?;
        let ours = st
            .borrow()
            .selection_shown
            .as_ref()
            .is_some_and(|s| pick(s, v));
        (!ours).then_some(st)
    };
    engine.watch(sel, TextSelection::FONT.index, move |e, v| {
        let Value::Font(font) = v else { return };
        if written(e, |s, v| matches!(v, Value::Font(f) if **f == s.font), v).is_some() {
            set_font(e, edit, font);
        }
    })?;
    engine.watch(sel, TextSelection::COLOR.index, move |e, v| {
        let Value::Color(c) = v else { return };
        if written(e, |s, v| matches!(v, Value::Color(c) if *c == s.color), v).is_some() {
            let name = color_name(*c);
            format(e, edit, move |doc, range| {
                doc.set_char_format(range, |f| {
                    let mut f = f.clone();
                    f.inline.color = Some(Arc::clone(&name));
                    f
                });
            });
        }
    })?;
    engine.watch(sel, TextSelection::ALIGNMENT.index, move |e, v| {
        let a = v.to_number() as i32;
        if written(e, |s, v| v.to_number() as i32 == s.alignment, v).is_some() {
            align(e, edit, a);
        }
    })?;
    engine.watch(sel, TextSelection::TEXT.index, move |e, v| {
        let text = v.to_js_string();
        let same = |s: &Shown, v: &Value| v.to_js_string().as_str() == s.text;
        if written(e, same, v).is_some() {
            replace(e, edit, text.as_str());
        }
    })?;
    Ok(())
}

/// Formats the selection as one step of the history and shows it.
fn format(engine: &Engine, edit: ObjectId, f: impl FnOnce(&mut RichText, std::ops::Range<usize>)) {
    let Some(st) = ops::ready(engine, edit) else {
        return;
    };
    format_step(&mut st.borrow_mut(), f);
    check(engine, "cursorSelection", publish(engine, edit, &st));
}

/// `cursorSelection.font = ...`: the selected text in that font, or
/// without a selection what is typed next.
fn set_font(engine: &Engine, edit: ObjectId, font: &Font) {
    let base = font_of(engine, edit);
    let (base_px, px) = (text_style(&base).pixel_size, text_style(font).pixel_size);
    let font = font.clone();
    let map = move |f: &CharFormat| -> CharFormat {
        let mut inline = f.inline.clone();
        inline.bold = font.weight >= 600;
        inline.italic = font.italic;
        inline.underline = font.underline;
        inline.strike = font.strikeout;
        let named = !font.family.is_empty()
            && (font.family != base.family || font.fallback_families() != base.fallback_families());
        inline.family = named.then(|| Arc::from(font.family.as_str()));
        inline.fallback_families = font
            .fallback_families()
            .filter(|rest| named && !rest.is_empty())
            .map(|rest| Arc::new(rest.iter().map(|n| Arc::from(n.as_str())).collect()));
        if (px - base_px * inline.scale).abs() > 0.01 {
            inline.pixel_size = Some(px / inline.scale.max(0.01));
        }
        CharFormat {
            inline,
            whole_font: true,
            image: f.image.clone(),
        }
    };
    let Some(st) = ops::ready(engine, edit) else {
        return;
    };
    {
        let mut s = st.borrow_mut();
        if s.rich.is_none() {
            return;
        }
        if s.model.has_selection() {
            format_step(&mut s, |doc, range| doc.set_char_format(range, &map));
        } else {
            let here = format_here(&s).unwrap_or_default();
            let at = s.model.cursor_byte();
            if let Some(r) = s.rich.as_mut() {
                r.typing = Some((at, Arc::new(map(&here))));
            }
        }
    }
    check(engine, "cursorSelection", publish(engine, edit, &st));
}
