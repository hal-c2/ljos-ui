//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.

// Shared with budget.rs and application_font.rs, which stay programs of their own.
#[path = "../common/mod.rs"]
mod common;

mod a11y;
mod anchors;
mod animation;
mod blocks;
mod boundary_faults;
mod children_bench;
mod collect_once;
mod drag;
mod effects;
mod error_boundary;
mod flickable;
mod focus;
mod grab;
mod gradient;
mod handlers;
mod highlighting;
mod hover;
mod image;
mod incubation;
mod inherit;
mod items;
mod keys;
mod layer;
mod layouts;
mod live_input;
mod loader;
mod metrics;
mod no_pictures;
mod paint_item;
mod particles;
mod pointer;
mod qml;
mod repeater;
mod resource_faults;
mod rich_edit_typing;
mod rich_text;
mod root_context;
mod roots;
mod safe_area;
mod scene;
mod script_imports;
mod scripts_prepared;
mod shader_source;
mod shapes;
mod shell_faults;
mod shell_hold;
mod shell_reload;
mod sprites;
mod states;
mod system_prefs;
mod table_select;
mod task_faults;
mod text;
mod text_input;
mod touch;
mod transition;
mod view_incubation;
mod view_model_swap;
mod views;
mod window_root;
