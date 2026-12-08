//! All of this example is `Main.ljos`, `Video.ljos` and `Peer.ljos`:
//!
//! ```text
//! cargo build -p ljos_cli --features webrtc
//! target/debug/ljos run examples/webrtc/Main.ljos
//! target/debug/ljos render examples/webrtc --out webrtc.png
//! target/debug/ljos run examples/webrtc/Video.ljos
//! target/debug/ljos run --fake-media-devices examples/webrtc/Video.ljos
//! ```
//!
//! Alice and Bob are two `PeerConnection`s in one window. Alice opens a
//! data channel, each hands the other its description and candidates
//! directly, and once the channel opens each says hello; the window shows
//! what each got. In `Video.ljos` Alice sends Bob her camera and microphone
//! (or bars and a tone), and the window shows and plays what Bob receives.
//! This crate is only here so the workspace holds it.
