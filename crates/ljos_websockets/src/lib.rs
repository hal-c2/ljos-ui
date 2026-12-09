//! `QtWebSockets`: a WebSocket client (RFC 6455) for QML, ws:// and wss://.
//!
//! A `WebSocket` is connected while it is `active`, has a `url` and the
//! application is started (Ljos.Lifecycle, ARCHITECTURE.md §8.2): hidden,
//! the application closes its sockets, and shown again it opens them anew.
//! Messages arrive on the Engine thread through its inbox, which wakes it;
//! between them nothing runs (see `net`).
//!
//! An application registers this crate like any other native module, by
//! calling [`register`]; `ljos run`, `render` and `test` already do.

mod driver;
mod net;
mod types;

use ljos_engine::Engine;

pub use types::WebSocket;

/// Whether the sockets an engine opens from then on reach the network.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Network {
    /// They connect to their servers (the default).
    #[default]
    Real,
    /// None does: each fails at once as having no network access, as a
    /// fetch of an application without it does
    /// (`ljos_platform::NoNetwork`), so that what the application shows
    /// never depends on a server answering in time (an offscreen render).
    None,
}

/// Chooses whether the sockets `engine` opens from then on reach the
/// network.
pub fn set_network(engine: &Engine, network: Network) {
    driver::set_network(engine, network);
}

/// Registers `QtWebSockets 1.0` with `engine`, and Ljós's own name for
/// it, `Ljos.Net` (docs/DIALECT.md §4.1). One registration serves every
/// version an import names (Qt's `6.0`, `6.10`): the type is there since
/// `1.0`.
pub fn register(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtWebSockets" 1.0 => [WebSocket]));
    engine.register_module(ljos_engine::module!("Ljos.Net" 1.0 => [WebSocket]));
    engine.on_destroyed(driver::destroyed);
    ljos_platform::on_lifecycle(engine, driver::lifecycle);
}
