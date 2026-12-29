//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.

mod alias;
mod compat;
mod corpus;
mod doc_comments;
mod golden;
mod handlers;
mod keys;
mod layered;
mod ljos_files;
mod messages;
mod module_imports;
mod native_returns;
mod object_types;
mod off_objects;
mod oracle;
mod project;
mod qt_table_names;
mod reach;
mod read_only;
mod reload;
mod singletons;
mod stand_in_spans;
mod text;
mod through;
mod tier;
mod tier1;
mod translation_rules;
mod translator;
mod tsc_declarations;
mod tsc_oracle;
mod tsc_runs;
mod value_casts;
mod value_members;
mod worker;
