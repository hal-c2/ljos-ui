//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.

mod drawn_dialogs;
mod fetch_idle;
mod fetch_memory;
mod task_idle;
mod worker_order;
mod workers_left_out;
mod xhr_left_out;
