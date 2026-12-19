//! Plain text laid out with one baked face, left to right.
//!
//! The same text, style and constraints give the same lines and the same
//! pen positions as the full text engine (`ljos_text`) does for left to
//! right text with no shaping beyond kerning: advances snapped as it snaps
//! them, kerning and spacing rounded as it rounds them, lines broken where
//! it breaks them, and text elided as it elides it. Everything is in whole
//! 1/64 pixels, so a device without a floating-point unit lays text out
//! with integer arithmetic only.
//!
//! Lines break after a run of spaces and after a hyphen or dash (not before
//! a digit), and always at `\n`, `\r`, U+2028 and U+2029. Scripts that
//! need a shaper or a dictionary to break are out of reach of a bake: their
//! characters lay out one by one, and a word too wide for its line breaks
//! where [`Wrap`] allows.

use alloc::vec::Vec;
use core::ops::Range;

use crate::format::{Face, Mask, NO_INK};

/// What replaces cut text.
pub const ELLIPSIS: char = '\u{2026}';

/// A thousandth of a pixel in 1/16384 pixel: how near the end of a line's
/// content a space may start and still hang.
const HANG_SLACK: i64 = 16;

/// Extra space, in 1/64 pixel: after every character, and after every
/// space as well.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Spacing {
    /// After every character.
    pub letter_64: i32,
    /// After every space, on top of `letter_64`.
    pub word_64: i32,
}

/// Where lines may break when they have a width.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Wrap {
    /// Only at line breaks in the text.
    #[default]
    None,
    /// Between words; a word wider than the line overflows it.
    Word,
    /// Wherever the line is full, inside a word too.
    Anywhere,
    /// Between words where one fits, inside a word otherwise.
    WordOrAnywhere,
}

/// Where text that does not fit is cut.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Elide {
    /// Not at all.
    #[default]
    None,
    /// At the start.
    Left,
    /// In the middle.
    Middle,
    /// At the end.
    Right,
}

/// Where a line sits across the width.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Align {
    /// At the left.
    #[default]
    Left,
    /// Centred.
    Center,
    /// At the right.
    Right,
}

/// The distance from one line's top to the next.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LineHeight {
    /// The face's line height.
    #[default]
    Natural,
    /// The face's line height times this many 64ths (64 is once).
    Scaled(u32),
    /// This many 1/64 pixels.
    Fixed(u32),
}

/// Everything a layout takes besides the text and its face.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Params {
    /// The width text has to fit, in 1/64 pixel. Wrapping, eliding and
    /// alignment to the right or centre take it; without one a line is as
    /// wide as its text and aligns within the widest line.
    pub width_64: Option<i32>,
    /// The height text has to fit, in 1/64 pixel. Only [`Elide::Right`]
    /// looks at it: lines below it are dropped and the last shown one
    /// ends in an ellipsis.
    pub height_64: Option<i32>,
    /// Line breaking.
    pub wrap: Wrap,
    /// Eliding.
    pub elide: Elide,
    /// Keep at most this many lines; 0 keeps all.
    pub max_lines: u32,
    /// Distance between lines.
    pub line_height: LineHeight,
    /// Alignment across the width.
    pub align: Align,
    /// Letter and word spacing.
    pub spacing: Spacing,
}

/// One glyph where the layout put it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    /// Glyph index in the face ([`Face::index`], or the replacement).
    pub glyph: u32,
    /// The pen's x from its line's left edge, in 1/64 pixel.
    pub x_64: i32,
    /// The byte of the text it shows; an ellipsis has the byte where the
    /// cut starts.
    pub byte: u32,
}

/// One shown line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Its glyphs in [`Layout::glyphs`].
    pub glyphs: Range<usize>,
    /// The bytes of the text it shows, cut or not, its line break included.
    pub bytes: Range<usize>,
    /// Its left edge from the layout's, in 1/64 pixel: where alignment
    /// put it.
    pub x_64: i32,
    /// Its width in 1/64 pixel. A wrapped line does not count the spaces
    /// it was wrapped after.
    pub width_64: i32,
    /// Its top from the layout's top, in 1/64 pixel.
    pub top_64: i32,
    /// Its baseline from the layout's top, in 1/64 pixel.
    pub baseline_64: i32,
    /// Text of it was replaced by an ellipsis.
    pub elided: bool,
}

/// A laid-out text.
#[derive(Debug, Clone)]
pub struct Layout<'f> {
    face: Face<'f>,
    /// Every shown glyph, line after line.
    pub glyphs: Vec<Placed>,
    /// The shown lines; never none, since empty text has a line too.
    pub lines: Vec<Line>,
    /// Width of the widest line when nothing wraps or elides, by advances
    /// alone (Qt's `advanceWidth`), in 1/64 pixel.
    pub advance_64: i32,
    /// [`Self::advance_64`] with the ink of each line's last glyph that
    /// reaches past its advance (Qt's `implicitWidth`).
    pub natural_width_64: i32,
    /// Width of the widest shown line (Qt's `contentWidth`).
    pub content_width_64: i32,
    /// Height of the shown lines (Qt's `contentHeight`).
    pub content_height_64: i32,
    /// Height every line `max_lines` allows wants, whatever `height_64`
    /// is (Qt's `implicitHeight`).
    pub implicit_height_64: i32,
    /// Lines were dropped or text was cut.
    pub truncated: bool,
    /// Shown glyphs drawn as the replacement because their character was
    /// not baked. Never dropped: each shows as the font's replacement
    /// glyph and is counted here, for the program and its tests to see.
    pub missing: u32,
}

/// A character with its glyph and advances.
#[derive(Debug, Clone, Copy)]
struct Item {
    byte: u32,
    ch: char,
    glyph: u32,
    /// Snapped, with kerning and spacing, in 1/64 pixel.
    adv: i32,
    /// Unsnapped, with kerning and spacing, in 1/16384 pixel.
    exact: i64,
}

fn is_space(c: char) -> bool {
    c == ' ' || c == '\u{a0}'
}

fn is_break(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `a / b` rounded down, for `b > 0`.
fn floor_div(a: i64, b: i64) -> i64 {
    a.div_euclid(b)
}

/// The glyphs of `chars` and their advances, appended to `out`: each
/// character kerned against the one after it, as a shaper kerns a run.
fn items(
    face: &Face<'_>,
    chars: impl Iterator<Item = (u32, char)>,
    spacing: Spacing,
    out: &mut Vec<Item>,
) {
    let start = out.len();
    out.extend(chars.map(|(byte, ch)| stub(face, byte, ch)));
    measure(face, &mut out[start..], spacing);
}

/// A character's item before [`measure`].
fn stub(face: &Face<'_>, byte: u32, ch: char) -> Item {
    Item {
        byte,
        ch,
        glyph: face.index(ch).unwrap_or(face.replacement()),
        adv: 0,
        exact: 0,
    }
}

/// The advances of one run of characters.
fn measure(face: &Face<'_>, run: &mut [Item], spacing: Spacing) {
    for i in 0..run.len() {
        let item = run[i];
        let kern = run
            .get(i + 1)
            .map_or(0, |next| face.kern_units(item.glyph, next.glyph));
        let kern_q = face.units_q(i32::from(kern));
        let word = if is_space(item.ch) {
            spacing.word_64
        } else {
            0
        };
        let spacing_q = i64::from(spacing.letter_64.saturating_add(word)) * 256;
        // What shaping adds is rounded to 1/64 pixel on its own, halves
        // up and a 256th of noise over, as the full engine rounds it.
        let added = floor_div(kern_q + spacing_q + 129, 256);
        let own = i64::from(face.glyph(item.glyph).advance_64);
        run[i].adv = i32::try_from(own + added).unwrap_or(i32::MAX);
        run[i].exact = face.units_q(i32::from(face.advance_units(item.glyph))) + kern_q + spacing_q;
    }
}

/// How far `item`'s ink reaches past its advance, in 1/64 pixel: the ink's
/// right edge in whole pixels against the advance rounded, as the full
/// engine counts a line's last glyph.
fn overhang(face: &Face<'_>, item: &Item) -> i32 {
    let right = face.glyph(item.glyph).ink_right;
    if right == NO_INK {
        return 0;
    }
    let advance = (i64::from(item.adv) + 32).div_euclid(64);
    let past = (i64::from(right) - advance).max(0) * 64;
    // At most an i16's pixels: no wider than an `i32` of 1/64 pixel.
    past as i32
}

/// The advances of `items` added up, at most as wide as an `i32` holds.
fn width(items: &[Item]) -> i32 {
    saturate(items.iter().map(|i| i64::from(i.adv)).sum())
}

/// `n` in an `i32`, as near as one goes: text that wide is drawn nowhere,
/// and is measured without overflowing.
fn saturate(n: i64) -> i32 {
    n.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// Whether a line may end after `items[i]`, when words are kept whole.
fn word_end(items: &[Item], start: usize, i: usize) -> bool {
    let c = items[i].ch;
    let next = items.get(i + 1).map(|n| n.ch);
    // A no-break space glues what is on either side of it.
    if c == '\u{a0}' {
        return false;
    }
    if c == ' ' {
        return next != Some(' ');
    }
    let after_word = i > start && !is_space(items[i - 1].ch);
    match c {
        '-' => after_word && !next.is_some_and(|n| n.is_ascii_digit() || is_space(n)),
        '\u{2010}' | '\u{2013}' => after_word && !next.is_some_and(is_space),
        _ => false,
    }
}

/// Whether a line may end after `items[i]` when it may break between any
/// two letters (CSS's `word-break: break-all`, which the full engine asks
/// its breaker for): Unicode's line breaking rules (UAX #14) with letters
/// and digits breakable between each other, so punctuation still keeps to
/// the character before or after it.
fn anywhere_end(items: &[Item], i: usize) -> bool {
    let c = items[i].ch;
    let Some(n) = items.get(i + 1).map(|n| n.ch) else {
        return true;
    };
    if n == ' ' {
        return false;
    }
    if c == ' ' {
        return true;
    }
    // Closing punctuation, `!` `?`, separators, hyphens, the ellipsis,
    // glue and quotes never start a line.
    let never_first = matches!(
        n,
        ')' | ']'
            | '}'
            | '!'
            | '?'
            | '.'
            | ','
            | ':'
            | ';'
            | '/'
            | '-'
            | '|'
            | '%'
            | '\u{2010}'
            | '\u{2013}'
            | '\u{2026}'
            | '\u{a0}'
            | '"'
            | '\''
            | '\u{b0}'
            | '\u{2030}'
    );
    // Opening punctuation, glue, quotes and currency signs never end one.
    let never_last = matches!(
        c,
        '(' | '['
            | '{'
            | '\u{a0}'
            | '"'
            | '\''
            | '\u{bf}'
            | '\u{a1}'
            | '$'
            | '+'
            | '\u{a3}'
            | '\u{a5}'
            | '\u{20ac}'
    );
    // A hyphen before a digit may end a line too: breaking anywhere,
    // digits are letters like any other.
    !(never_first || never_last)
}

/// A line found by [`break_lines`]: items, and whether it was wrapped
/// rather than ended by its paragraph.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Broken {
    items: Range<usize>,
    wrapped: bool,
    /// Its paragraph's index.
    para: usize,
    /// Its items' unsnapped advances added up, hanging spaces included, in
    /// 1/16384 pixel.
    exact: i64,
    /// How much of [`Self::exact`] its last spaces hang past it, in 1/16384
    /// pixel: all of them before a wrap, only as far as they cross the
    /// limit where its paragraph ends.
    hanging: i64,
}

/// Whether a line may break before `items[i]`, the first of a paragraph
/// being `items[start]`.
fn soft(items: &[Item], start: usize, i: usize, wrap: Wrap) -> bool {
    i > start
        && match wrap {
            Wrap::Anywhere => anywhere_end(items, i - 1),
            _ => word_end(items, start, i - 1),
        }
}

/// The full engine's greedy line breaking, over characters: a line ends
/// where the next character would cross its limit, at the last place
/// before it a line may break, or else, where a word may be cut
/// (`emergency`), before that character; a word longer than the line
/// overflows it, and spaces hang past the limit. The `k`th line of the
/// text is broken at `limits[k]`, or at `max` past the end of `limits`
/// (all in 1/16384 pixel).
fn break_lines(
    items: &[Item],
    paragraphs: &[Paragraph],
    max: i64,
    limits: &[i64],
    wrap: Wrap,
    out: &mut Vec<Broken>,
) {
    out.clear();
    let emergency = wrap != Wrap::Word;
    for (para, p) in paragraphs.iter().enumerate() {
        let (first, end) = (p.items.start, p.items.end);
        if first == end {
            out.push(Broken {
                items: first..first,
                wrapped: false,
                para,
                exact: 0,
                hanging: 0,
            });
            continue;
        }
        let mut i = first;
        while i < end {
            let limit = limits.get(out.len()).copied().unwrap_or(max);
            let start = i;
            let mut x = 0_i64;
            let mut regular: Option<(usize, i64)> = None;
            let mut fallback: Option<(usize, i64)> = None;
            let mut wrapped = false;
            while i < end {
                // Never at the start of a line, so a line always takes
                // something and too long a word overflows.
                if soft(items, first, i, wrap) {
                    if x != 0 {
                        regular = Some((i, x));
                    }
                } else if emergency && x != 0 {
                    fallback = Some((i, x));
                }
                let next = x + items[i].exact;
                // Only plain spaces hang: a no-break space is a letter.
                if next <= limit || items[i].ch == ' ' {
                    (x, i) = (next, i + 1);
                    continue;
                }
                if let Some((at, before)) = regular.or(fallback) {
                    (i, x, wrapped) = (at, before, true);
                    break;
                }
                (x, i) = (next, i + 1);
            }
            let spaces: i64 = items[start..i]
                .iter()
                .rev()
                .take_while(|item| item.ch == ' ')
                .map(|item| item.exact)
                .sum();
            // Spaces spaced to less than nothing (a negative word
            // spacing) hang not at all.
            let spaces = spaces.max(0);
            let hanging = if wrapped {
                spaces
            } else {
                (x - limit).clamp(0, spaces)
            };
            out.push(Broken {
                items: start..i,
                wrapped,
                para,
                exact: x,
                hanging,
            });
        }
    }
}

/// [`break_lines`] at `max`, so that each line's last glyph keeps its ink
/// inside it, as the full engine breaks: a line whose last glyph's ink
/// crosses the width is broken again a little shorter, and the lines after
/// it anew. A line that can be no shorter keeps its ink past the width.
fn break_inside(
    face: &Face<'_>,
    items: &[Item],
    paragraphs: &[Paragraph],
    max_64: i32,
    wrap: Wrap,
    out: &mut Vec<Broken>,
) {
    let max = i64::from(max_64) * 256;
    let reach = i64::from(face.size_64()) * 256;
    // By advances and the most ink can reach first, and by the snapped
    // advances and the last glyph's ink only near the width.
    let crosses = |line: &Broken| {
        if line.exact + reach <= max {
            return false;
        }
        let glyphs = &items[line.items.clone()];
        let past = glyphs.last().map_or(0, |last| overhang(face, last));
        past > 0 && width(glyphs).saturating_add(past) > max_64
    };
    let mut limits: Vec<i64> = Vec::new();
    break_lines(items, paragraphs, max, &limits, wrap, out);
    let mut from = 0;
    while let Some((index, exact)) = out
        .iter()
        .enumerate()
        .skip(from)
        .find_map(|(i, l)| crosses(l).then_some((i, l.exact)))
    {
        let before = out[index].items.clone();
        limits.resize(index, max);
        // A hundredth of a pixel shorter, as the full engine asks.
        limits.push((exact - 164).min(max));
        break_lines(items, paragraphs, max, &limits, wrap, out);
        from = if out.get(index).map(|l| &l.items) == Some(&before) {
            index + 1
        } else {
            index
        };
    }
}

/// How many characters an elide keeps at each end when `keep` survive.
fn split(mode: Elide, keep: usize) -> (usize, usize) {
    match mode {
        Elide::Left => (0, keep),
        // Both ends alike: an odd number counts as the even one below.
        Elide::Middle => (keep / 2, keep / 2),
        Elide::Right | Elide::None => (keep, 0),
    }
}

fn step(mode: Elide) -> usize {
    if mode == Elide::Middle { 2 } else { 1 }
}

/// `src` cut to fit `max_64` with an ellipsis where text went, into `out`;
/// `None` when it fits as it is and `force` is not set. `src` is one line
/// of characters laid out on their own.
fn elide(
    face: &Face<'_>,
    src: &[Item],
    mode: Elide,
    max_64: i32,
    force: bool,
    spacing: Spacing,
    out: &mut Vec<Item>,
) -> Option<()> {
    let total = width(src);
    if !force && total <= max_64 {
        return None;
    }
    out.clear();
    items(face, core::iter::once((0, ELLIPSIS)), spacing, out);
    let ellipsis = width(out);
    out.clear();
    if ellipsis > max_64 {
        return Some(());
    }
    // Widths only grow with the characters kept, so bisect: the widest cut
    // whose width without the ellipsis's kerning fits.
    let n = src.len();
    let kept = |keep: usize| {
        let (head, tail) = split(mode, keep);
        width(&src[..head]).saturating_add(width(&src[n - tail..]))
    };
    let avail = max_64 - ellipsis;
    let (mut lo, mut hi) = (0, n / step(mode));
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if kept(mid * step(mode)) <= avail {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut keep = lo * step(mode);
    loop {
        let (head, tail) = split(mode, keep.min(n));
        let at = src.get(head).map_or_else(
            || src.last().map_or(0, |l| l.byte + l.ch.len_utf8() as u32),
            |i| i.byte,
        );
        out.clear();
        let chars = src[..head]
            .iter()
            .map(|i| (i.byte, i.ch))
            .chain(core::iter::once((at, ELLIPSIS)))
            .chain(src[n - tail..].iter().map(|i| (i.byte, i.ch)));
        items(face, chars, spacing, out);
        // The estimate leaves out kerning against the ellipsis: check the
        // real width and give up one more step if it is over.
        if keep == 0 || width(out) <= max_64 {
            return Some(());
        }
        keep = keep.saturating_sub(step(mode));
    }
}

/// One paragraph of the text: its characters' items and its bytes, its
/// line break included, and where its characters end, before that break.
struct Paragraph {
    items: Range<usize>,
    bytes: Range<usize>,
    content_end: usize,
}

/// Lay `text` out in `face`.
#[must_use]
pub fn layout<'f>(face: &Face<'f>, text: &str, params: &Params) -> Layout<'f> {
    // A line break that ends the text starts no line of its own, but the
    // text wants its height (as the full engine has it).
    let ends_in_break = text.ends_with('\n');
    let body = text.strip_suffix('\n').unwrap_or(text);

    let mut all: Vec<Item> = Vec::new();
    let mut paragraphs = Vec::new();
    let (mut from, mut first) = (0, 0);
    let mut chars = body.char_indices().peekable();
    while let Some((b, c)) = chars.next() {
        if !is_break(c) {
            all.push(stub(face, u32::try_from(b).unwrap_or(u32::MAX), c));
            continue;
        }
        let mut next = b + c.len_utf8();
        if c == '\r' && chars.peek().is_some_and(|(_, n)| *n == '\n') {
            chars.next();
            next += 1;
        }
        // Kerning stops at a line break: each paragraph is its own run.
        measure(face, &mut all[first..], params.spacing);
        paragraphs.push(Paragraph {
            items: first..all.len(),
            bytes: from..next,
            content_end: b,
        });
        (from, first) = (next, all.len());
    }
    measure(face, &mut all[first..], params.spacing);
    paragraphs.push(Paragraph {
        items: first..all.len(),
        bytes: from..body.len(),
        content_end: body.len(),
    });

    // A width of nothing or less is none, as the full engine takes it: the
    // text neither wraps nor elides.
    let width_64 = params.width_64.filter(|w| *w > 0);
    let wraps = params.wrap != Wrap::None && width_64.is_some();
    let mut broken = Vec::new();
    let mut advance_64 = 0;
    let mut natural_width_64 = 0;
    for p in &paragraphs {
        let line = &all[p.items.clone()];
        let w = width(line);
        advance_64 = advance_64.max(w);
        natural_width_64 =
            natural_width_64.max(w.saturating_add(line.last().map_or(0, |l| overhang(face, l))));
    }
    match width_64.filter(|_| wraps) {
        Some(max) => break_inside(face, &all, &paragraphs, max, params.wrap, &mut broken),
        None => broken.extend(paragraphs.iter().enumerate().map(|(para, p)| Broken {
            items: p.items.clone(),
            wrapped: false,
            para,
            exact: 0,
            hanging: 0,
        })),
    }

    // Vertically every line is the face's: lines are a pitch apart, and the
    // last keeps what is left of its own height, down to a whole pixel.
    let natural = face.line_height() * 64;
    let pitch = match params.line_height {
        LineHeight::Natural => natural,
        LineHeight::Scaled(s) => {
            i32::try_from(i64::from(natural) * i64::from(s) / 64).unwrap_or(natural)
        }
        LineHeight::Fixed(px) => i32::try_from(px).unwrap_or(natural),
    };
    let tail = i32::try_from(floor_div(i64::from(natural - pitch), 64).max(0) * 64).unwrap_or(0);
    let height_of = |lines: usize| {
        i32::try_from(lines)
            .unwrap_or(i32::MAX)
            .saturating_mul(pitch)
            .saturating_add(tail)
    };

    let total = broken.len();
    let by_count = match params.max_lines {
        0 => total,
        n => total.min(n as usize),
    };
    let mut implicit_height_64 = height_of(by_count);
    if ends_in_break && by_count == total {
        implicit_height_64 = height_of(total + 1);
    }
    let mut visible = by_count;
    if params.elide == Elide::Right
        && width_64.is_some()
        && let Some(limit) = params.height_64.filter(|h| *h >= 0)
    {
        visible = (1..=by_count)
            .take_while(|k| height_of(*k) <= limit)
            .count()
            .max(1);
    }

    let mut truncated = visible < total;
    // A line that is cut: its items instead of the text's.
    let mut cut: Option<(usize, Vec<Item>)> = None;
    if let Some(max) = width_64 {
        if truncated && params.elide == Elide::Right {
            // The last shown line takes the rest of its paragraph and ends
            // in an ellipsis, because text follows it.
            let last = &broken[visible - 1];
            let para = paragraphs[last.para].items.end;
            let mut rest = Vec::new();
            items(
                face,
                all[last.items.start..para].iter().map(|i| (i.byte, i.ch)),
                params.spacing,
                &mut rest,
            );
            let mut out = Vec::new();
            elide(
                face,
                &rest,
                Elide::Right,
                max,
                true,
                params.spacing,
                &mut out,
            );
            cut = Some((visible - 1, out));
        } else if !truncated && total == 1 && !wraps && params.elide != Elide::None {
            let mut out = Vec::new();
            if elide(
                face,
                &all,
                params.elide,
                max,
                false,
                params.spacing,
                &mut out,
            )
            .is_some()
            {
                cut = Some((0, out));
                truncated = true;
            }
        }
    }
    broken.truncate(visible);

    let mut glyphs = Vec::with_capacity(all.len() + 1);
    let mut lines = Vec::with_capacity(broken.len());
    let mut missing = 0;
    let mut content_width_64 = 0;
    let replacement = face.replacement();
    for (n, b) in broken.iter().enumerate() {
        let elided = cut.as_ref().is_some_and(|(at, _)| *at == n);
        let line: &[Item] = match &cut {
            Some((at, out)) if *at == n => out,
            _ => &all[b.items.clone()],
        };
        // Spaces that hang keep the shaper's advances and are no part of
        // the line's width; the rest are snapped. A glyph hangs where it
        // starts at or past the content's end (within a thousandth of a
        // pixel), as the full engine decides it.
        let hanging = if elided { 0 } else { b.hanging };
        let content = b.exact - hanging;
        let hangs = |pen: i64, exact: i64| {
            hanging > 0 && (pen >= content - HANG_SLACK || pen + exact <= HANG_SLACK)
        };
        let first = glyphs.len();
        // The shaper's pen, and what the snapped glyphs before it gave up.
        let (mut pen, mut shift) = (0_i64, 0_i64);
        let mut width_64 = 0;
        let mut last = None;
        for item in line {
            glyphs.push(Placed {
                glyph: item.glyph,
                x_64: saturate(floor_div(pen - shift + 128, 256)),
                byte: item.byte,
            });
            missing += u32::from(item.glyph == replacement);
            if !hangs(pen, item.exact) {
                shift += item.exact - i64::from(item.adv) * 256;
                width_64 = saturate(i64::from(width_64) + i64::from(item.adv));
                last = Some(item);
            }
            pen += item.exact;
        }
        // The ink of the last glyph that reaches past its advance counts,
        // as the full engine counts it in a line's width.
        width_64 = width_64.saturating_add(last.map_or(0, |last| overhang(face, last)));
        content_width_64 = content_width_64.max(width_64);
        let para = &paragraphs[b.para];
        // To the next line's first character, or to the paragraph's end
        // (its line break) for its last line; one that was cut ends where
        // its paragraph's characters do.
        let start = all
            .get(b.items.start)
            .filter(|_| !b.items.is_empty())
            .map_or(para.bytes.start, |i| i.byte as usize);
        let end = if elided {
            para.content_end
        } else if b.wrapped {
            all[b.items.end].byte as usize
        } else {
            para.bytes.end
        };
        // A line cut to nothing (not even an ellipsis fits) holds no text,
        // and the full engine gives it the empty range at the start.
        let bytes = if elided && line.is_empty() {
            0..0
        } else {
            start..end.max(start)
        };
        let top_64 = i32::try_from(n).unwrap_or(i32::MAX).saturating_mul(pitch);
        lines.push(Line {
            glyphs: first..glyphs.len(),
            bytes,
            x_64: 0,
            width_64,
            top_64,
            baseline_64: top_64.saturating_add(face.ascent_64()),
            elided,
        });
    }
    let across = width_64.unwrap_or(content_width_64);
    for line in &mut lines {
        let room = across.saturating_sub(line.width_64);
        line.x_64 = match params.align {
            Align::Left => 0,
            Align::Center => room.div_euclid(2),
            Align::Right => room,
        };
    }
    Layout {
        face: *face,
        content_height_64: height_of(lines.len()),
        glyphs,
        lines,
        advance_64,
        natural_width_64,
        content_width_64,
        implicit_height_64,
        truncated,
        missing,
    }
}

impl<'f> Layout<'f> {
    /// The face it was laid out in.
    #[must_use]
    pub fn face(&self) -> &Face<'f> {
        &self.face
    }

    /// Every shown glyph's coverage, placed in whole pixels from the
    /// layout's top left: what a renderer draws. Glyphs without ink (a
    /// space) have none.
    ///
    /// The pen is rounded to a whole pixel and so is the baseline; the
    /// advances between them stay exact, so text is as wide as the full
    /// engine lays it out and no glyph drifts by more than half a pixel.
    pub fn masks(&self) -> impl Iterator<Item = Mask<'f>> + '_ {
        let face = self.face;
        self.lines.iter().flat_map(move |line| {
            self.glyphs[line.glyphs.clone()]
                .iter()
                .filter_map(move |p| {
                    let g = face.glyph(p.glyph);
                    if g.width == 0 || g.height == 0 {
                        return None;
                    }
                    let pen = (i64::from(line.x_64) + i64::from(p.x_64) + 32).div_euclid(64);
                    let base = (i64::from(line.baseline_64) + 32).div_euclid(64);
                    Some(Mask {
                        x: saturate(pen + i64::from(g.left)),
                        y: saturate(base - i64::from(g.top)),
                        width: g.width,
                        height: g.height,
                        coverage: face.coverage(),
                        data: face.mask(&g),
                    })
                })
        })
    }

    /// How many lines are shown.
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }
}
