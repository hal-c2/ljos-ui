//! Localisation for Ljós (ARCHITECTURE.md §15).
//!
//! - [`Catalog`]: the translations of one language, keyed as Qt keys them.
//! - [`ts`]: the translator-facing `.ts` XML, read and written (feature `ts`).
//! - [`message`]: ICU MessageFormat, what `t` messages are written in.
//! - [`po`]: `.po` catalogues of ICU messages, read and written (feature `po`).
//! - [`Ljl`]: the binary runtime format, read in place from mapped bytes.
//! - [`PluralForms`]: which numerus form a count selects.
//! - [`I18n`]: catalogues, UI language and locale together; what `qsTr` asks.
//! - [`arg`][]: `String.prototype.arg`.
//! - [`zone`]: the local time zone and its names at an instant.
//!
//! Without its `std` feature the crate needs only an allocator: catalogues,
//! messages, plural rules, numbers and dates work as they do on a desktop.
//! What the operating system says is left out: the environment's locale
//! (every category is the `C` locale), the zone database and the local zone
//! (a zone comes from a POSIX rule or tzfile(5) bytes the host has).

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

pub mod arg;
pub mod calendar;
pub mod catalog;
pub mod collate;
pub mod datetime;
pub mod i18n;
pub mod ljl;
pub mod locale;
pub mod message;
mod number;
pub mod plural;
#[cfg(feature = "po")]
pub mod po;
#[cfg(feature = "ts")]
pub mod ts;
pub mod tz;
pub mod zone;

pub use catalog::{Catalog, Entry, Messages, Translation};
pub use collate::Collator;
pub use i18n::I18n;
pub use ljl::{Ljl, LjlError};
pub use locale::{DataSizeFormat, LocaleInfo, SystemLocale};
pub use message::{Message, MessageError, Plurals, Value};
pub use plural::PluralForms;
pub use tz::{LocalTime, TimeZone};
pub use zone::{LocalZone, ZoneNames};
