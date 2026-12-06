//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.

mod discover;
mod front;
mod imports;
mod oracle;
mod qt;
