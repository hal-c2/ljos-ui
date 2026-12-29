//! `Ljos.WebRtc` as a module library: `ljos_webrtc`'s own `register`,
//! behind the header the runtime's loader reads before it calls it
//! (docs/research/15-runtime-modules.md §3.2). It takes `ljos_media` from
//! the media library, which the set's manifest has the runtime load first.

use ljos_media_module as _;

ljos_dylib::export_module!(["Ljos.WebRtc"], ljos_webrtc::register);
