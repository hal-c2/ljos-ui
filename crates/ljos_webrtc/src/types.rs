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
use ljos_engine::{Atom, Cx, EngineError, LjosObject, ObjectId, QtObject, Value, ljos_impl};

use crate::driver;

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
