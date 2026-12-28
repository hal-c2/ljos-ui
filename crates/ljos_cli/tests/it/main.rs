//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.

mod android_jni;
mod android_text_input;
mod broken_pipe;
mod built_from;
// What it stands in for are Linux's tools; the command itself is not.
#[cfg(target_os = "linux")]
mod bundle;
mod check;
mod check_lint;
mod check_members;
mod check_tier;
// The build script's.
#[path = "../../build/commit.rs"]
mod commit;
mod design;
mod device_types;
mod docs_site;
mod fmt;
mod i18n;
mod migrate;
mod migrate_layouts;
mod new;
mod own_types;
mod packed_parts;
mod reload_after_write;
mod run;
mod shaders;
mod skills_examples;
mod smoke;
mod test;
mod tsc_accepts;
mod typescript;
