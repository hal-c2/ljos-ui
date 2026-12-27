//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.

mod bidi;
mod bounds;
mod cache;
mod fallback;
mod layout;
mod no_letters;
mod no_woff;
mod ranged;
mod rich_fuzz;
// Streams Markdown, which a build without `markdown` shows as plain text.
#[cfg(feature = "markdown")]
mod rich_stream;
mod system_font_tracking;
mod woff;
