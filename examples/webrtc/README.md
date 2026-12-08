# WebRTC: a data channel, and a video call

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

## A video call

`Video.ljos` is the webrtc samples' `peerconnection/pc1` page: Alice sends
her camera and her microphone, and Bob shows the picture that arrives,
plays the sound on the speaker and says how loud it is. Without a camera
Alice sends colour bars, and without a microphone a tone. The picture
goes as H.264 and the sound as Opus, each encoded and decoded on a thread
of its own.

`--fake-media-devices` (or `LJOS_FAKE_MEDIA_DEVICES=1`) gives the program
Chromium's fake devices in place of the machine's: a camera whose picture
moves and says its number along the bottom, and a microphone that hears
440 Hz. The call then runs end to end on a machine with neither, as in CI:

```sh
cargo run -p ljos_cli --features webrtc -- run examples/webrtc/Video.ljos
cargo run -p ljos_cli --features webrtc -- render examples/webrtc --entry Video.ljos --settle 3000 --out video.png --fake-media-devices
```
