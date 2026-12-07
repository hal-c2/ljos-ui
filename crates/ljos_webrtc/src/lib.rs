//! `Ljos.WebRtc`: W3C WebRTC peer connections and data channels for QML.
//!
//! `PeerConnection` is `RTCPeerConnection` and `DataChannel` is
//! `RTCDataChannel`, with a request id and a `resolved`/`rejected` signal
//! where a browser returns a promise, so a script shim can make the
//! browser's API of them. `MediaTrack`, `RtpTransceiver`, `RtpSender` and
//! `RtpReceiver` are their W3C namesakes: a connection sends and receives
//! H.264 video (Constrained Baseline) and Opus audio, encoded and decoded
//! on threads of their own (see `media`).
//!
//! The protocols are webrtc-rs's sans-IO `rtc` crate. It owns no thread,
//! clock or socket: the Engine thread drives each connection (see
//! `driver`), its timers are Engine timers, and its datagrams go over UDP
//! sockets whose threads sleep in the kernel until one arrives (see
//! `net`). A connection with nothing to do costs nothing; one that is
//! connected wakes only for the protocols' own timers (ICE consent and
//! keepalives, SCTP's heartbeat).
//!
//! An application links this crate through the `webrtc` feature of `ljos`
//! and calls [`register`].

pub mod audio;
pub mod codec;
mod driver;
mod errors;
mod media;
mod net;
mod types;

use ljos_engine::{Engine, Version};

pub use media::{VideoTap, set_audio_source, tap_audio, tap_video};
pub use net::Network;
pub use types::{
    DataChannel, MediaTrack, PeerConnection, RtpReceiver, RtpSender, RtpTransceiver, WebRtc,
};

/// Registers `Ljos.WebRtc 1.0` with `engine`.
pub fn register(engine: &Engine) {
    engine.register_module(ljos_engine::module!("Ljos.WebRtc" 1.0 => [
        PeerConnection,
        DataChannel,
        MediaTrack,
        RtpTransceiver,
        RtpSender,
        RtpReceiver,
    ]));
    engine.register_singleton::<WebRtc>("Ljos.WebRtc", Version::new(1, 0));
    engine.on_destroyed(driver::destroyed);
}

/// Chooses what carries the datagrams of the connections made from then
/// on: UDP (the default) or [`Network::Memory`], a network inside the
/// application that keeps time with the Engine's clock, for tests.
pub fn set_network(engine: &Engine, network: Network) {
    driver::set_network(engine, network);
}
