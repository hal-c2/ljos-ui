//! Gherkin runner for the `features/` ledger (ARCHITECTURE.md §18).
//!
//! Steps talk to a [`backend::Backend`]; they never see egui or kittest types.
//! A scenario tagged `@qt-parity` can run on real Qt (`qml6`) and on Ljós.

pub mod acceptance;
pub mod author;
pub mod backend;
pub mod catalogue;
pub mod checkout;
pub mod filter;
pub mod fixture;
pub mod lint;
pub mod runner;
pub mod side_streams;
pub mod steps;
pub mod value;
pub mod wake_cause;
pub mod watchdog;
pub mod web;
pub mod world;
