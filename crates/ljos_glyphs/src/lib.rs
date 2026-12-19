//! Glyphs baked at build time, and plain text laid out with them.
//!
//! A device with no operating system and a few hundred kilobytes of memory
//! has no room for a shaper, a font file's tables or an outline rasterizer.
//! What it shows is known when the program is built, though: the
//! characters its strings and translations write, the numbers and dates
//! it formats, and the sizes and weights its text is set in. A build bakes
//! exactly those (`ljos glyphs`, the crate `ljos_glyphs_bake`) into one
//! read-only blob, and this crate reads it from flash and lays text out
//! with it, with the same advances and line breaks the full text engine
//! gives the same text (docs/research/16-small-devices.md, "Baked glyphs").
//!
//! | Module | Role |
//! |---|---|
//! | [`format`] | the blob: [`Bake`], its [`Face`]s and their [`Glyph`]s, read in place |
//! | [`write`] | building a blob (alloc only; the baker's half) |
//! | [`layout`] | lines, wrapping at spaces and after hyphens, eliding with "…", alignment |
//!
//! # The blob
//!
//! Every number is little-endian and read with `from_le_bytes`, so the blob
//! needs no alignment and is read where it lies (a `&'static [u8]` in
//! flash). Lengths are in bytes, offsets from the blob's start.
//!
//! ```text
//! header   24 B  "LJGB" · u16 version · u16 fonts · u16 faces · u16 0
//!                · u32 length · u32 fonts' offset · u32 faces' offset
//! font     28 B  u16 units per em · u16 weight · u16 flags (1: italic)
//!                · u16 0 · u32 characters · u32 characters' offset
//!                · u32 kerning pairs · u32 pairs' offset · u32 advances' offset
//!   characters   u32 code points, ascending
//!   advances     u16 font units, one per character, then the replacement's
//!   pairs     6 B  u16 left · u16 right (indexes of characters) · i16 font units,
//!                ascending by (left, right)
//! face     48 B  u16 font · u16 flags (1: A4 masks, 2: italic asked, 4: slanted)
//!                · u16 weight asked · u16 family's length · u32 family's offset
//!                · u32 size (1/64 px) · i32 ascent · i32 descent · i32 underline
//!                · i32 line width (all 1/64 px) · u32 glyphs' offset
//!                · u32 masks' offset · u32 masks' length · u32 0
//!   glyphs   16 B  u16 advance (1/64 px) · i16 left · i16 top · u16 width
//!                · u16 height (px) · u32 mask's offset in the face's masks
//!                · i16 ink's right edge (px, i16::MIN for none);
//!                one per character of the font, then the replacement
//!   mask         A8: a byte per pixel; A4: rows of ⌈width/2⌉ bytes, the
//!                left pixel in the high nibble, coverage = nibble × 17
//! ```
//!
//! A font is one face file of the bake, with what every size of it shares:
//! the characters it was baked for, their advances and its kerning in font
//! units, so those are stored once whatever the sizes. The unsnapped
//! advances are there because the full engine decides where a line wraps
//! by them, and the snapped ones (a face's) are what it places glyphs
//! by. A face is one text style the program names (a family, a weight, a
//! slant and a size) at the font that serves it.
//!
//! # Coverage masks, for a renderer
//!
//! [`layout::Layout::masks`] yields each glyph as a [`format::Mask`]: a
//! rectangle of whole pixels relative to the layout's top left, and its
//! coverage rows (A4 or A8, [`format::Coverage`]). A renderer blends its
//! colour into the target by the coverage; nothing else of the bake reaches
//! it.

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

pub mod format;
pub mod layout;
pub mod write;

pub use format::{Bake, Coverage, Face, FormatError, Glyph, Mask, NO_INK, StyleKey};
pub use layout::{
    Align, ELLIPSIS, Elide, Layout, Line, LineHeight, Params, Placed, Spacing, Wrap,
    layout as lay_out,
};
