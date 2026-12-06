# WebRTC data channel

Two `PeerConnection`s in one window and a data channel between them, as
the webrtc samples' `datachannel/basic` page has in a browser
(ARCHITECTURE.md §7.10). `Peer.ljos` carries the offer, the answer and each
candidate to the other end; `Main.ljos` makes the call and, once the
channel is open, each end says hello. The datagrams go over UDP on this
machine.

`Ljos.WebRtc` is opt-in, so `ljos` is built with its `webrtc` feature:

```sh
cargo run -p ljos_cli --features webrtc -- run examples/webrtc/Main.ljos
cargo run -p ljos_cli --features webrtc -- render examples/webrtc --out webrtc.png
```

`ljos render` takes its picture on a virtual clock, so there the two
connections talk over a network inside the program instead of UDP.
