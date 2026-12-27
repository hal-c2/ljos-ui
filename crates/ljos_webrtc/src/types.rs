//! The QML types: `PeerConnection` (W3C `RTCPeerConnection`),
//! `DataChannel` (`RTCDataChannel`) and the `WebRtc` singleton.
//!
//! What a browser does through a promise a `PeerConnection` does through a
//! request id: the method returns it, and `resolved(request, value)` or
//! `rejected(request, name, message)` follows on a later turn, the name a
//! DOMException's. What a browser throws at once (`createDataChannel` on a
//! closed connection, `send` on a channel that is not open) is thrown
//! here too, as `"<name>: <message>"`.

use ljos_engine::ljos_singleton;
use ljos_engine::{
    Atom, ConvertError, Cx, EngineError, LjosList, LjosObject, LjosValue, ObjectId, QtObject,
    TypeTag, Value, ljos_impl,
};

use crate::{driver, media};

/// A signal's argument of one of this module's object types, so the
/// checker types a handler's parameter: `#[ljos(object = ..)]` names one
/// type for all of a signal's arguments, and `track` gives three.
macro_rules! object_argument {
    ($name:ident, $type:literal) => {
        pub(crate) struct $name(pub Option<ObjectId>);
        impl LjosValue for $name {
            fn type_tag() -> TypeTag {
                TypeTag::Object(Some(Atom::intern($type)))
            }
            fn to_value(&self) -> Value {
                self.0.to_value()
            }
            fn from_value(v: &Value) -> Result<Self, ConvertError> {
                Option::<ObjectId>::from_value(v).map($name)
            }
        }
    };
}
object_argument!(ReceiverArgument, "RtpReceiver");
object_argument!(TrackArgument, "MediaTrack");
object_argument!(TransceiverArgument, "RtpTransceiver");

/// `track`'s stream ids, a `list<string>` to the checker.
pub(crate) struct StreamsArgument(pub Vec<String>);
impl LjosValue for StreamsArgument {
    fn type_tag() -> TypeTag {
        TypeTag::List(Some(Atom::intern("string")))
    }
    fn to_value(&self) -> Value {
        Value::list(
            self.0
                .iter()
                .map(|s| Value::String(Atom::from(s.as_str())))
                .collect(),
        )
    }
    fn from_value(v: &Value) -> Result<Self, ConvertError> {
        Vec::<String>::from_value(v).map(StreamsArgument)
    }
}

/// `PeerConnection` (Ljos.WebRtc): one end of a WebRTC connection.
#[derive(Debug, LjosObject)]
#[ljos(module = "Ljos.WebRtc", name = "PeerConnection", extends = QtObject)]
pub struct PeerConnection {
    #[ljos(base)]
    pub object: QtObject,
    /// `[{urls, username, credential}]`. Read when the connection is
    /// first used; M0 gathers host candidates only, so it is kept, not
    /// yet asked.
    #[ljos(notify)]
    pub ice_servers: Value,
    /// `"all"` or `"relay"`, read when the connection is first used.
    #[ljos(notify)]
    pub ice_transport_policy: Atom,
    /// `"balanced"`, `"max-compat"` or `"max-bundle"`, read when the
    /// connection is first used.
    #[ljos(notify)]
    pub bundle_policy: Atom,
    #[ljos(notify, readonly)]
    pub signaling_state: Atom,
    #[ljos(notify, readonly)]
    pub ice_gathering_state: Atom,
    #[ljos(notify, readonly)]
    pub ice_connection_state: Atom,
    #[ljos(notify, readonly)]
    pub connection_state: Atom,
    /// The state of `RTCPeerConnection.sctp`: empty while there is no
    /// SCTP transport, then `"connecting"`, `"connected"`, `"closed"`.
    #[ljos(notify, readonly)]
    pub sctp_state: Atom,
    /// `{type, sdp}`, or null.
    #[ljos(notify, readonly)]
    pub local_description: Value,
    #[ljos(notify, readonly)]
    pub remote_description: Value,
    #[ljos(notify, readonly)]
    pub current_local_description: Value,
    #[ljos(notify, readonly)]
    pub pending_local_description: Value,
    #[ljos(notify, readonly)]
    pub current_remote_description: Value,
    #[ljos(notify, readonly)]
    pub pending_remote_description: Value,
    #[ljos(notify, readonly)]
    pub can_trickle_ice_candidates: bool,
}

impl Default for PeerConnection {
    fn default() -> Self {
        PeerConnection {
            object: QtObject::default(),
            ice_servers: Value::List(Default::default()),
            ice_transport_policy: Atom::from("all"),
            bundle_policy: Atom::from("balanced"),
            signaling_state: Atom::from("stable"),
            ice_gathering_state: Atom::from("new"),
            ice_connection_state: Atom::from("new"),
            connection_state: Atom::from("new"),
            sctp_state: Atom::EMPTY,
            local_description: Value::Null,
            remote_description: Value::Null,
            current_local_description: Value::Null,
            pending_local_description: Value::Null,
            current_remote_description: Value::Null,
            pending_remote_description: Value::Null,
            can_trickle_ice_candidates: false,
        }
    }
}

#[ljos_impl]
impl PeerConnection {
    /// The request `request` succeeded with `value`: a description for
    /// `createOffer` and `createAnswer`, undefined for the others.
    #[ljos(signal)]
    fn resolved(request: i32, value: Value);
    /// The request `request` failed: `name` is a DOMException's.
    #[ljos(signal)]
    fn rejected(request: i32, name: String, message: String);
    #[ljos(signal, name = "negotiationNeeded")]
    fn negotiation_needed();
    /// A local candidate, `{candidate, sdpMid, sdpMLineIndex,
    /// usernameFragment}`, for the application to carry to the other end;
    /// null once gathering is complete.
    #[ljos(signal, name = "iceCandidate")]
    fn ice_candidate(candidate: Value);
    /// The other end opened a channel.
    #[ljos(signal, name = "dataChannel", object = "DataChannel")]
    fn data_channel(channel: Option<ObjectId>);
    /// The other end sends on a section: its receiver, the receiver's
    /// track, the transceiver, and the ids of the streams the track is
    /// in. Told while the description that says so is applied, before its
    /// request resolves.
    #[ljos(signal)]
    fn track(
        receiver: ReceiverArgument,
        track: TrackArgument,
        transceiver: TransceiverArgument,
        streams: StreamsArgument,
    );

    #[ljos(invokable, name = "createOffer")]
    fn create_offer(cx: &Cx, options: Value) -> Result<i32, EngineError> {
        Ok(driver::create_offer(cx.engine, cx.this, &options))
    }

    #[ljos(invokable, name = "createAnswer")]
    fn create_answer(cx: &Cx, options: Value) -> Result<i32, EngineError> {
        Ok(driver::create_answer(cx.engine, cx.this, &options))
    }

    /// `description` null or undefined is the implicit description: an
    /// offer, or the answer when there is a remote offer.
    #[ljos(invokable, name = "setLocalDescription")]
    fn set_local_description(cx: &Cx, description: Value) -> Result<i32, EngineError> {
        Ok(driver::set_description(
            cx.engine,
            cx.this,
            &description,
            driver::Side::Local,
        ))
    }

    #[ljos(invokable, name = "setRemoteDescription")]
    fn set_remote_description(cx: &Cx, description: Value) -> Result<i32, EngineError> {
        Ok(driver::set_description(
            cx.engine,
            cx.this,
            &description,
            driver::Side::Remote,
        ))
    }

    /// `candidate` null, or one whose `candidate` is empty, is the end of
    /// the other end's candidates.
    #[ljos(invokable, name = "addIceCandidate")]
    fn add_ice_candidate(cx: &Cx, candidate: Value) -> Result<i32, EngineError> {
        Ok(driver::add_ice_candidate(cx.engine, cx.this, &candidate))
    }

    /// A channel to the other end, `init` an `RTCDataChannelInit`
    /// (`ordered`, `maxPacketLifeTime`, `maxRetransmits`, `protocol`,
    /// `negotiated`, `id`).
    #[ljos(invokable, name = "createDataChannel", object = "DataChannel")]
    fn create_data_channel(
        cx: &Cx,
        label: Value,
        init: Value,
    ) -> Result<Option<ObjectId>, EngineError> {
        driver::create_data_channel(cx.engine, cx.this, &label, &init)
            .map(Some)
            .map_err(|r| EngineError::Invoke(r.thrown()))
    }

    /// Sends `track` (a `MediaTrack`) in the streams `streams` (their ids),
    /// in a transceiver of its kind that sends nothing, else a new one.
    #[ljos(invokable, name = "addTrack", object = "RtpSender")]
    fn add_track(cx: &Cx, track: Value, streams: Value) -> Result<Option<ObjectId>, EngineError> {
        media::add_track(cx.engine, cx.this, &track, &streams)
            .map(Some)
            .map_err(|r| EngineError::Invoke(r.thrown()))
    }

    /// A new transceiver for `trackOrKind` (a `MediaTrack`, or `"audio"`
    /// or `"video"`), `init` an `RTCRtpTransceiverInit` (`direction`,
    /// `streams`).
    #[ljos(invokable, name = "addTransceiver", object = "RtpTransceiver")]
    fn add_transceiver(
        cx: &Cx,
        track_or_kind: Value,
        init: Value,
    ) -> Result<Option<ObjectId>, EngineError> {
        media::add_transceiver(cx.engine, cx.this, &track_or_kind, &init)
            .map(Some)
            .map_err(|r| EngineError::Invoke(r.thrown()))
    }

    #[ljos(invokable, name = "getTransceivers", object = "RtpTransceiver")]
    fn get_transceivers(cx: &Cx) -> Result<LjosList, EngineError> {
        Ok(media::list(cx.engine, cx.this, media::Part::Transceiver))
    }

    #[ljos(invokable, name = "getSenders", object = "RtpSender")]
    fn get_senders(cx: &Cx) -> Result<LjosList, EngineError> {
        Ok(media::list(cx.engine, cx.this, media::Part::Sender))
    }

    #[ljos(invokable, name = "getReceivers", object = "RtpReceiver")]
    fn get_receivers(cx: &Cx) -> Result<LjosList, EngineError> {
        Ok(media::list(cx.engine, cx.this, media::Part::Receiver))
    }

    /// Closes the connection and its channels at once, without their
    /// signals, as W3C `close()` does; the other end hears of it.
    #[ljos(invokable)]
    fn close(cx: &Cx) -> Result<(), EngineError> {
        driver::close(cx.engine, cx.this);
        Ok(())
    }
}

/// `DataChannel` (Ljos.WebRtc): a channel of a `PeerConnection`, made by
/// its `createDataChannel` or handed out by its `dataChannel` signal.
#[derive(Debug, LjosObject)]
#[ljos(module = "Ljos.WebRtc", name = "DataChannel", extends = QtObject, uncreatable)]
pub struct DataChannel {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, readonly)]
    pub label: Atom,
    #[ljos(notify, readonly)]
    pub ordered: bool,
    /// -1 when unset.
    #[ljos(notify, readonly)]
    pub max_packet_life_time: i32,
    /// -1 when unset.
    #[ljos(notify, readonly)]
    pub max_retransmits: i32,
    #[ljos(notify, readonly)]
    pub protocol: Atom,
    #[ljos(notify, readonly)]
    pub negotiated: bool,
    /// The SCTP stream id; -1 until one is chosen.
    #[ljos(notify, readonly)]
    pub id: i32,
    /// `"connecting"`, `"open"`, `"closing"`, `"closed"`.
    #[ljos(notify, readonly)]
    pub ready_state: Atom,
    /// Bytes sent and not yet taken by the transport.
    #[ljos(notify, readonly)]
    pub buffered_amount: i32,
    #[ljos(notify)]
    pub buffered_amount_low_threshold: i32,
}

impl Default for DataChannel {
    fn default() -> Self {
        DataChannel {
            object: QtObject::default(),
            label: Atom::EMPTY,
            ordered: true,
            max_packet_life_time: -1,
            max_retransmits: -1,
            protocol: Atom::EMPTY,
            negotiated: false,
            id: -1,
            ready_state: Atom::from("connecting"),
            buffered_amount: 0,
            buffered_amount_low_threshold: 0,
        }
    }
}

#[ljos_impl]
impl DataChannel {
    #[ljos(signal)]
    fn opened();
    /// `data` is a string when `binary` is false, else an ArrayBuffer.
    #[ljos(signal)]
    fn message(data: Value, binary: bool);
    #[ljos(signal, name = "bufferedAmountLow")]
    fn buffered_amount_low();
    #[ljos(signal)]
    fn error(name: String, message: String);
    #[ljos(signal)]
    fn closing();
    #[ljos(signal)]
    fn closed();

    /// Sends `text` as a string message.
    #[ljos(invokable)]
    fn send(cx: &Cx, text: Value) -> Result<(), EngineError> {
        driver::send(cx.engine, cx.this, driver::Payload::Text(&text))
            .map_err(|r| EngineError::Invoke(r.thrown()))
    }

    /// Sends the bytes of an ArrayBuffer, a typed array or a DataView as a
    /// binary message.
    #[ljos(invokable, name = "sendBinary")]
    fn send_binary(cx: &Cx, data: Value) -> Result<(), EngineError> {
        driver::send(cx.engine, cx.this, driver::Payload::Bytes(&data))
            .map_err(|r| EngineError::Invoke(r.thrown()))
    }

    #[ljos(invokable)]
    fn close(cx: &Cx) -> Result<(), EngineError> {
        driver::close_channel(cx.engine, cx.this);
        Ok(())
    }
}

/// `WebRtc` (Ljos.WebRtc), a singleton: whether WebRTC is here.
#[derive(Debug, LjosObject)]
#[ljos(module = "Ljos.WebRtc", name = "WebRtc", uncreatable)]
#[ljos_singleton]
pub struct WebRtc {
    /// True wherever the module is registered: a build without the
    /// `webrtc` feature has no `Ljos.WebRtc` to import.
    #[ljos(readonly, constant)]
    pub available: bool,
}

impl Default for WebRtc {
    fn default() -> Self {
        WebRtc { available: true }
    }
}

/// `MediaTrack` (Ljos.WebRtc): audio or video to send, as W3C's
/// `MediaStreamTrack`; or, made by a connection, what the other end sends.
///
/// A video track sends its `camera`'s pictures, else a `pattern`. An
/// audio track sends its `microphone`'s sound, else the source the
/// application gave it (`ljos_webrtc::set_audio_source`), else a sine of
/// `tone` hertz, else silence. A received video track is shown in its
/// `videoOutput`, and a received audio track plays on its `audioOutput`.
/// `undefined` takes any of the four away again (Qt's code says `null`).
/// A track costs nothing until a connected connection sends it.
#[derive(Debug, LjosObject)]
#[ljos(module = "Ljos.WebRtc", name = "MediaTrack", extends = QtObject)]
pub struct MediaTrack {
    #[ljos(base)]
    pub object: QtObject,
    /// `"audio"` or `"video"`; when left empty, video with a camera or a
    /// pattern and audio without.
    #[ljos(notify)]
    pub kind: Atom,
    #[ljos(notify)]
    pub label: Atom,
    /// W3C's `id`: a UUID made with the track, or, for a received track,
    /// the one the other end's description names.
    #[ljos(notify, readonly)]
    pub track_id: Atom,
    /// False sends silence or black, as W3C's `enabled`; here, nothing.
    #[ljos(notify)]
    pub enabled: bool,
    /// A received track is muted until its first packet comes.
    #[ljos(notify, readonly)]
    pub muted: bool,
    /// `"live"` or `"ended"`.
    #[ljos(notify, readonly)]
    pub ready_state: Atom,
    /// The `Camera` a video track sends.
    #[ljos(notify, reset, object = "Camera")]
    pub camera: Option<ObjectId>,
    /// The `AudioInput` whose microphone an audio track sends, at its
    /// volume and silent while it is muted. The microphone captures only
    /// while a connection sends the track.
    #[ljos(notify, reset, object = "AudioInput")]
    pub microphone: Option<ObjectId>,
    /// The hertz of the sine an audio track with no other source sends;
    /// 0 for silence.
    #[ljos(notify)]
    pub tone: f64,
    /// A picture a video track with no camera sends, 30 times a second:
    /// `"bars"`, colour bars with a stripe that moves across them (what
    /// a browser's fake camera shows), or `""` for none.
    #[ljos(notify)]
    pub pattern: Atom,
    /// Where a received video track shows its pictures: a `VideoOutput`
    /// or a `VideoSink`.
    #[ljos(notify, reset)]
    pub video_output: Option<ObjectId>,
    /// Where a received audio track plays: an `AudioOutput`, at its
    /// volume and silent while it is muted; nowhere while it is unset.
    /// What comes late is dropped rather than waited for.
    #[ljos(notify, reset, object = "AudioOutput")]
    pub audio_output: Option<ObjectId>,
    /// Made by a connection for what the other end sends.
    #[ljos(notify, readonly)]
    pub remote: bool,
}

impl Default for MediaTrack {
    fn default() -> Self {
        MediaTrack {
            object: QtObject::default(),
            kind: Atom::EMPTY,
            label: Atom::EMPTY,
            track_id: Atom::EMPTY,
            enabled: true,
            muted: false,
            ready_state: Atom::from("live"),
            camera: None,
            microphone: None,
            tone: 0.0,
            pattern: Atom::EMPTY,
            video_output: None,
            audio_output: None,
            remote: false,
        }
    }
}

#[ljos_impl]
impl MediaTrack {
    /// The track ended by itself (its source went); not on `stop()`.
    #[ljos(signal)]
    fn ended();

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        if cx.get(MediaTrack::KIND)?.is_empty() {
            let kind = if cx.get(MediaTrack::CAMERA)?.is_some()
                || !cx.get(MediaTrack::PATTERN)?.is_empty()
            {
                "video"
            } else {
                "audio"
            };
            cx.set(MediaTrack::KIND, Atom::from(kind))?;
        }
        if cx.get(MediaTrack::TRACK_ID)?.is_empty() {
            cx.engine.set_internal(
                cx.this,
                MediaTrack::TRACK_ID,
                Atom::from(media::uuid().as_str()),
            )?;
        }
        Ok(())
    }

    /// Ends the track for good: every connection stops sending it.
    #[ljos(invokable)]
    fn stop(cx: &Cx) -> Result<(), EngineError> {
        cx.engine
            .set_internal(cx.this, MediaTrack::READY_STATE, Atom::from("ended"))?;
        Ok(())
    }
}

/// `RtpTransceiver` (Ljos.WebRtc): a media section of a connection, its
/// sender and its receiver, as W3C's `RTCRtpTransceiver`.
#[derive(Debug, LjosObject)]
#[ljos(module = "Ljos.WebRtc", name = "RtpTransceiver", extends = QtObject, uncreatable)]
pub struct RtpTransceiver {
    #[ljos(base)]
    pub object: QtObject,
    /// The section's `a=mid`, once a description that has it is
    /// applied; null before.
    #[ljos(notify, readonly)]
    pub mid: Value,
    /// `"sendrecv"`, `"sendonly"`, `"recvonly"`, `"inactive"`, or
    /// `"stopped"` once stopped. Setting it renegotiates.
    #[ljos(notify)]
    pub direction: Atom,
    /// The direction both descriptions agreed on; null until both are
    /// applied.
    #[ljos(notify, readonly)]
    pub current_direction: Value,
    #[ljos(notify, readonly, object = "RtpSender")]
    pub sender: Option<ObjectId>,
    #[ljos(notify, readonly, object = "RtpReceiver")]
    pub receiver: Option<ObjectId>,
}

impl Default for RtpTransceiver {
    fn default() -> Self {
        RtpTransceiver {
            object: QtObject::default(),
            mid: Value::Null,
            direction: Atom::from("sendrecv"),
            current_direction: Value::Null,
            sender: None,
            receiver: None,
        }
    }
}

#[ljos_impl]
impl RtpTransceiver {
    /// Stops sending and receiving for good; the section is rejected at
    /// the next negotiation.
    #[ljos(invokable)]
    fn stop(cx: &Cx) -> Result<(), EngineError> {
        media::stop_transceiver(cx.engine, cx.this);
        Ok(())
    }
}

/// `RtpSender` (Ljos.WebRtc): what a transceiver sends, as W3C's
/// `RTCRtpSender`, with the counts of its outbound-rtp statistics.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.WebRtc", name = "RtpSender", extends = QtObject, uncreatable)]
pub struct RtpSender {
    #[ljos(base)]
    pub object: QtObject,
    /// The track sent; null for none.
    #[ljos(notify, readonly, object = "MediaTrack")]
    pub track: Option<ObjectId>,
    #[ljos(notify, readonly)]
    pub packets_sent: i32,
    /// Payload bytes, without the RTP headers.
    #[ljos(notify, readonly)]
    pub bytes_sent: f64,
    #[ljos(notify, readonly)]
    pub frames_encoded: i32,
}

/// `RtpReceiver` (Ljos.WebRtc): what a transceiver receives, as W3C's
/// `RTCRtpReceiver`, with the counts of its inbound-rtp statistics.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.WebRtc", name = "RtpReceiver", extends = QtObject, uncreatable)]
pub struct RtpReceiver {
    #[ljos(base)]
    pub object: QtObject,
    /// The received track, made with the transceiver.
    #[ljos(notify, readonly, object = "MediaTrack")]
    pub track: Option<ObjectId>,
    #[ljos(notify, readonly)]
    pub packets_received: i32,
    /// Payload bytes, without the RTP headers.
    #[ljos(notify, readonly)]
    pub bytes_received: f64,
    #[ljos(notify, readonly)]
    pub frames_decoded: i32,
    /// The RMS of the sound last decoded, 0 to 1 (an audio track's).
    #[ljos(notify, readonly)]
    pub audio_level: f64,
}
