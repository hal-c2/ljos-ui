//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.

mod appearance_faults;
mod audit;
mod controls;
mod enum_tags;
mod ljos_style;
mod navigation;
mod no_controls;
mod popups;
mod reset_tags;
mod scroll;
mod shadowed_methods;
mod shell_hold;
mod text_controls;
mod unread_bindings;
mod value_controls;
mod windows;
