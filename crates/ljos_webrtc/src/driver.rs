//! What runs each connection's `rtc` state machine, on the Engine thread.
//!
//! `rtc` is sans-IO: it reads no clock and opens no socket. Here the
//! Engine's clock is its clock, an Engine timer ([`Engine::call_at`]) is
//! its next deadline, and the [`Network`] carries its datagrams. A drive
//! of a connection hands it what arrived and what is due, then takes out
//! everything it has to say: datagrams to send, events (which become
//! properties and signals), messages of its channels, and its next
//! deadline. Nothing polls: a connection is driven when a datagram
//! arrives, when its deadline comes, or when a script asks something of
//! it.
//!
//! The hub's state is never borrowed while QML hears of anything: a drive
//! collects what it has to tell, lets go, then tells it, so a handler may
//! call back into any connection.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::BytesMut;
use ljos_engine::{Atom, Engine, ObjectId, Prop, Value};
use ljos_runtime::{Time, TimerId};
use rtc::data_channel::{RTCDataChannelId, RTCDataChannelInit, RTCDataChannelMessage};
use rtc::peer_connection::configuration::setting_engine::SettingEngineBuilder;
use rtc::peer_connection::configuration::{
    RTCBundlePolicy, RTCConfigurationBuilder, RTCIceTransportPolicy,
};
use rtc::peer_connection::event::{RTCDataChannelEvent, RTCPeerConnectionEvent};
use rtc::peer_connection::message::RTCMessage;
use rtc::peer_connection::sdp::{RTCSdpType, RTCSessionDescription};
use rtc::peer_connection::state::RTCPeerConnectionState;
use rtc::peer_connection::transport::{RTCIceCandidateInit, RTCSctpTransportState};
use rtc::peer_connection::{RTCPeerConnection, RTCPeerConnectionBuilder};
use rtc::sansio::Protocol;
use rtc::shared::{TaggedBytesMut, TransportContext, TransportProtocol};

use crate::errors::{self, Refusal};
use crate::media::{self, Media};
use crate::net::{self, Datagram, Endpoints, Network};
use crate::types::{DataChannel, PeerConnection};

/// Every connection of an engine, and how they reach each other.
#[derive(Default)]
pub(crate) struct Hub {
    st: RefCell<State>,
}

#[derive(Default)]
struct State {
    network: Network,
    conns: HashMap<ObjectId, Conn>,
    /// Each `DataChannel` object: its connection and its id there.
    channels: HashMap<ObjectId, (ObjectId, RTCDataChannelId)>,
    /// An `Instant` and the Engine time it stands for. `rtc` counts in
    /// `Instant`s; they are made from the Engine's clock, so a scenario's
    /// virtual clock is `rtc`'s clock too.
    epoch: Option<(Instant, Time)>,
    /// The memory network's hosts: each local address, and whose it is.
    routes: HashMap<SocketAddr, ObjectId>,
    hosts: u32,
}

/// One `PeerConnection`.
struct Conn {
    pc: Box<RTCPeerConnection>,
    /// The deadline asked of the Engine, if any.
    timer: Option<(TimerId, Time)>,
    /// A drive is due this turn.
    kicked: bool,
    requests: i32,
    /// Requests settled and not yet told, in order.
    settles: VecDeque<Settle>,
    /// Each channel `rtc` has, and its object.
    channels: HashMap<RTCDataChannelId, ObjectId>,
    /// ICE and connection states `rtc` reported before both descriptions
    /// were applied, told once they are ([`hold`]).
    held_ice: Option<String>,
    held_connection: Option<RTCPeerConnectionState>,
    /// The host candidates are to be gathered at the next drive.
    gather: bool,
    gathered: bool,
    endpoints: Option<Endpoints>,
    /// Datagrams from the memory network.
    inbox: VecDeque<Datagram>,
    sctp: Sctp,
    closed: bool,
    /// Its transceivers' objects, and what sends and receives on them.
    media: Media,
}

/// What `RTCPeerConnection.sctp` reads, kept here rather than read from
/// `rtc` as Chromium shows it (`features/webrtc/sctp-transport.feature`):
/// there from the moment a description with a data section is applied,
/// local or remote, `connecting` until the association is up, and
/// `closed` for good once the connection or its transport ends. `rtc` has
/// no transport until DTLS has started SCTP, and reads an association
/// that has not yet heard the other end's INIT as closed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Sctp {
    /// `sctp` is null.
    #[default]
    None,
    Connecting,
    Connected,
    Closed,
}

impl Sctp {
    fn as_str(self) -> &'static str {
        match self {
            Sctp::None => "",
            Sctp::Connecting => "connecting",
            Sctp::Connected => "connected",
            Sctp::Closed => "closed",
        }
    }

    /// The state once `rtc`'s transport reads `now`. Its `Closed` before
    /// the association was ever up is an answering end still waiting for
    /// INIT, not an end.
    fn after(self, now: Option<RTCSctpTransportState>) -> Sctp {
        match (self, now) {
            (Sctp::Connecting, Some(RTCSctpTransportState::Connected)) => Sctp::Connected,
            (Sctp::Connected, Some(RTCSctpTransportState::Closed)) => Sctp::Closed,
            (s, _) => s,
        }
    }

    /// The state once the connection reads `state`: a connection that
    /// failed or closed takes its transport with it.
    fn with_connection(self, state: RTCPeerConnectionState) -> Sctp {
        match (self, state) {
            (
                Sctp::Connecting | Sctp::Connected,
                RTCPeerConnectionState::Failed | RTCPeerConnectionState::Closed,
            ) => Sctp::Closed,
            (s, _) => s,
        }
    }
}

/// Whether `d` has a data section, which makes the SCTP transport.
fn has_data_section(d: &RTCSessionDescription) -> bool {
    d.sdp.lines().any(|l| l.starts_with("m=application"))
}

enum Settle {
    Resolved(i32, Value),
    Rejected(i32, Refusal),
}

/// What a drive tells QML once the hub is let go.
enum Tell {
    State(Prop<Atom>, String),
    Description,
    NegotiationNeeded,
    Candidate(Option<RTCIceCandidateInit>),
    Open(RTCDataChannelId, Option<ChannelInfo>),
    ChannelState(RTCDataChannelId, &'static str, &'static str),
    BufferedLow(RTCDataChannelId),
    ChannelError(RTCDataChannelId),
    Message(RTCDataChannelId, RTCDataChannelMessage),
    Channel(ObjectId, i32, i32),
    /// The transceivers changed: see [`media::sync`].
    Media,
    Settle(Settle),
}

/// What a channel the other end opened says of itself.
struct ChannelInfo {
    label: String,
    ordered: bool,
    max_packet_life_time: Option<u16>,
    max_retransmits: Option<u16>,
    protocol: String,
    negotiated: bool,
    id: Option<u16>,
}

pub(crate) fn hub(e: &Engine) -> Rc<Hub> {
    e.extension::<Hub>()
}

/// Chooses what connections made from here on are carried over.
pub(crate) fn set_network(e: &Engine, network: Network) {
    hub(e).st.borrow_mut().network = network;
}

impl State {
    fn epoch(&mut self, e: &Engine) -> (Instant, Time) {
        *self.epoch.get_or_insert_with(|| (Instant::now(), e.now()))
    }

    fn instant(&mut self, e: &Engine, t: Time) -> Instant {
        let (i0, t0) = self.epoch(e);
        i0 + t.saturating_since(t0)
    }

    fn now(&mut self, e: &Engine) -> Instant {
        let t = e.now();
        self.instant(e, t)
    }

    /// The connection of `obj`, made the first time it is used from the
    /// configuration its properties hold then.
    fn conn(&mut self, e: &Engine, obj: ObjectId) -> Result<&mut Conn, Refusal> {
        if !self.conns.contains_key(&obj) {
            let now = self.now(e);
            let pc = build(e, obj, now)?;
            self.conns.insert(
                obj,
                Conn {
                    pc: Box::new(pc),
                    timer: None,
                    kicked: false,
                    requests: 0,
                    settles: VecDeque::new(),
                    channels: HashMap::new(),
                    gather: false,
                    gathered: false,
                    held_ice: None,
                    held_connection: None,
                    endpoints: None,
                    inbox: VecDeque::new(),
                    sctp: Sctp::None,
                    closed: false,
                    media: Media::default(),
                },
            );
        }
        Ok(self.conns.get_mut(&obj).expect("made above"))
    }
}

fn build(e: &Engine, obj: ObjectId, now: Instant) -> Result<RTCPeerConnection, Refusal> {
    let read = |p: Prop<Atom>| {
        e.untrack(|| e.get(obj, p))
            .map(|a| a.to_string())
            .unwrap_or_default()
    };
    let policy = read(PeerConnection::ICE_TRANSPORT_POLICY);
    let bundle = read(PeerConnection::BUNDLE_POLICY);
    let config = RTCConfigurationBuilder::new()
        .with_ice_transport_policy(RTCIceTransportPolicy::from(policy.as_str()))
        .with_bundle_policy(RTCBundlePolicy::from(bundle.as_str()))
        .build();
    RTCPeerConnectionBuilder::new()
        .with_configuration(config)
        .with_setting_engine(SettingEngineBuilder::new().build())
        .with_media_engine(media::media_engine())
        .build(now)
        .map_err(Refusal::from)
}

/// What the media half of a connection works on, lent by [`media_of`] and
/// [`media_make`] with the hub held: no QML may run while it is.
pub(crate) struct Access<'a> {
    pub pc: &'a mut RTCPeerConnection,
    pub media: &'a mut Media,
    pub closed: bool,
    /// `rtc`'s instant for the Engine's now.
    pub now: Instant,
}

/// `f` on the media of `obj`'s connection, if it has one.
pub(crate) fn media_of<R>(e: &Engine, obj: ObjectId, f: impl FnOnce(Access<'_>) -> R) -> Option<R> {
    let hub = hub(e);
    let mut st = hub.st.borrow_mut();
    let now = st.now(e);
    let conn = st.conns.get_mut(&obj)?;
    Some(f(Access {
        pc: &mut conn.pc,
        media: &mut conn.media,
        closed: conn.closed,
        now,
    }))
}

/// `f` on the media of `obj`'s connection, made if it is not yet.
pub(crate) fn media_make<R>(
    e: &Engine,
    obj: ObjectId,
    f: impl FnOnce(Access<'_>) -> R,
) -> Result<R, Refusal> {
    let hub = hub(e);
    let mut st = hub.st.borrow_mut();
    let now = st.now(e);
    let conn = st.conn(e, obj)?;
    Ok(f(Access {
        pc: &mut conn.pc,
        media: &mut conn.media,
        closed: conn.closed,
        now,
    }))
}

/// Asks for a drive of `obj` this turn, once however often it is asked.
pub(crate) fn kick(e: &Engine, obj: ObjectId) {
    let hub = hub(e);
    let mut st = hub.st.borrow_mut();
    let Some(conn) = st.conns.get_mut(&obj) else {
        return;
    };
    if conn.kicked || conn.closed {
        return;
    }
    conn.kicked = true;
    drop(st);
    e.call_at(e.now(), move |e| drive(e, obj));
}

/// A new request id of `obj`, settled with `outcome` on a later turn.
fn request(e: &Engine, obj: ObjectId, outcome: impl FnOnce(&mut Conn, Instant) -> Settle) -> i32 {
    let hub = hub(e);
    let mut st = hub.st.borrow_mut();
    let now = st.now(e);
    let id = match st.conn(e, obj) {
        Ok(conn) => {
            conn.requests += 1;
            let id = conn.requests;
            let settle = if conn.closed {
                Settle::Rejected(id, Refusal::closed())
            } else {
                match outcome(conn, now) {
                    Settle::Resolved(_, v) => Settle::Resolved(id, v),
                    Settle::Rejected(_, r) => Settle::Rejected(id, r),
                }
            };
            conn.settles.push_back(settle);
            id
        }
        Err(refusal) => {
            // Without a connection there is nothing to drive: tell it
            // directly, on the next turn as a drive would.
            drop(st);
            e.call_at(e.now(), move |e| {
                tell(e, obj, vec![Tell::Settle(Settle::Rejected(1, refusal))]);
            });
            return 1;
        }
    };
    let closed = st.conns.get(&obj).is_some_and(|c| c.closed);
    drop(st);
    if closed {
        // A closed connection has no drives; its refusals still come.
        e.call_at(e.now(), move |e| {
            let settles = take_settles(e, obj);
            tell(e, obj, settles);
        });
    } else {
        kick(e, obj);
    }
    id
}

fn take_settles(e: &Engine, obj: ObjectId) -> Vec<Tell> {
    let hub = hub(e);
    let mut st = hub.st.borrow_mut();
    st.conns
        .get_mut(&obj)
        .map(|c| c.settles.drain(..).map(Tell::Settle).collect())
        .unwrap_or_default()
}

fn resolved(v: Value) -> Settle {
    Settle::Resolved(0, v)
}

fn rejected(r: impl Into<Refusal>) -> Settle {
    Settle::Rejected(0, r.into())
}

pub(crate) fn create_offer(e: &Engine, obj: ObjectId, _options: &Value) -> i32 {
    request(e, obj, |conn, _| match conn.pc.create_offer(None) {
        Ok(d) => resolved(description_value(&d)),
        Err(err) => rejected(err),
    })
}

pub(crate) fn create_answer(e: &Engine, obj: ObjectId, _options: &Value) -> i32 {
    request(e, obj, |conn, _| match conn.pc.create_answer(None) {
        Ok(d) => resolved(description_value(&d)),
        Err(err) => rejected(err),
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Local,
    Remote,
}

pub(crate) fn set_description(e: &Engine, obj: ObjectId, v: &Value, side: Side) -> i32 {
    let parsed = parse_description(e, v);
    request(e, obj, |conn, now| {
        let d = match parsed {
            Ok(Some(d)) => d,
            Ok(None) if side == Side::Local => {
                // The implicit description (W3C §4.4.1.5): an answer to a
                // remote offer, else an offer.
                let made = if conn.pc.remote_description().is_some()
                    && conn
                        .pc
                        .local_description()
                        .is_none_or(|l| l.sdp_type != RTCSdpType::Offer)
                    && conn
                        .pc
                        .remote_description()
                        .is_some_and(|r| r.sdp_type == RTCSdpType::Offer)
                {
                    conn.pc.create_answer(None)
                } else {
                    conn.pc.create_offer(None)
                };
                match made {
                    Ok(d) => d,
                    Err(err) => return rejected(err),
                }
            }
            Ok(None) => return rejected(errors::type_error("a remote description is needed")),
            Err(r) => return rejected(r),
        };
        let data = has_data_section(&d);
        let r = match side {
            Side::Local => conn.pc.set_local_description(now, d),
            Side::Remote => conn.pc.set_remote_description(now, d),
        };
        match r {
            Ok(()) => {
                // Mids, directions and tracks are told before this settles.
                conn.media.dirty = true;
                if side == Side::Local && !conn.gathered {
                    conn.gather = true;
                }
                // The drive that settles this tells the new state first.
                if data && conn.sctp == Sctp::None {
                    conn.sctp = Sctp::Connecting;
                }
                resolved(Value::Undefined)
            }
            Err(err) => rejected(err),
        }
    })
}

pub(crate) fn add_ice_candidate(e: &Engine, obj: ObjectId, v: &Value) -> i32 {
    let init = parse_candidate(e, v);
    request(e, obj, |conn, _| match init {
        Ok(None) => {
            if conn.pc.remote_description().is_none() {
                rejected(Refusal::new(
                    errors::INVALID_STATE,
                    "there is no remote description",
                ))
            } else {
                resolved(Value::Undefined)
            }
        }
        Ok(Some(init)) => match conn.pc.add_remote_candidate(init) {
            Ok(()) => resolved(Value::Undefined),
            Err(err) => rejected(err),
        },
        Err(r) => rejected(r),
    })
}

pub(crate) fn create_data_channel(
    e: &Engine,
    obj: ObjectId,
    label: &Value,
    init: &Value,
) -> Result<ObjectId, Refusal> {
    let label = text(e, label);
    let init = channel_init(e, init)?;
    let hub = hub(e);
    let mut st = hub.st.borrow_mut();
    let conn = st.conn(e, obj)?;
    if conn.closed {
        return Err(Refusal::closed());
    }
    let (id, info) = {
        let dc = conn.pc.create_data_channel(&label, Some(init))?;
        let id = dc.id();
        (id, info_of(&dc))
    };
    drop(st);
    let channel = make_channel(e, obj, &info, "connecting")?;
    let mut st = hub.st.borrow_mut();
    if let Some(conn) = st.conns.get_mut(&obj) {
        conn.channels.insert(id, channel);
    }
    st.channels.insert(channel, (obj, id));
    drop(st);
    kick(e, obj);
    Ok(channel)
}

fn make_channel(
    e: &Engine,
    pc: ObjectId,
    info: &ChannelInfo,
    state: &str,
) -> Result<ObjectId, Refusal> {
    let opt = |v: Option<u16>| v.map_or(-1, i32::from);
    e.create_native(
        DataChannel {
            label: Atom::from(info.label.as_str()),
            ordered: info.ordered,
            max_packet_life_time: opt(info.max_packet_life_time),
            max_retransmits: opt(info.max_retransmits),
            protocol: Atom::from(info.protocol.as_str()),
            negotiated: info.negotiated,
            id: opt(info.id),
            ready_state: Atom::from(state),
            ..DataChannel::default()
        },
        Some(pc),
    )
    .inspect(|&channel| {
        // `bufferedAmountLowThreshold` goes to `rtc` as it is set.
        let _ = e.watch(
            channel,
            DataChannel::BUFFERED_AMOUNT_LOW_THRESHOLD.index,
            move |e, v| {
                let threshold = u32::try_from(v.to_number().max(0.0) as u64).unwrap_or(u32::MAX);
                let hub = hub(e);
                let mut st = hub.st.borrow_mut();
                let Some(&(obj, id)) = st.channels.get(&channel) else {
                    return;
                };
                if let Some(mut dc) = st.conns.get_mut(&obj).and_then(|c| c.pc.data_channel(id)) {
                    dc.set_buffered_amount_low_threshold(threshold);
                }
            },
        );
    })
    .map_err(|err| Refusal::new("OperationError", err.to_string()))
}

fn info_of(dc: &rtc::data_channel::RTCDataChannel<'_>) -> ChannelInfo {
    ChannelInfo {
        label: dc.label().to_string(),
        ordered: dc.ordered(),
        max_packet_life_time: dc.max_packet_life_time(),
        max_retransmits: dc.max_retransmits(),
        protocol: dc.protocol().to_string(),
        negotiated: dc.negotiated(),
        id: dc.stream_id(),
    }
}

pub(crate) enum Payload<'a> {
    Text(&'a Value),
    Bytes(&'a Value),
}

pub(crate) fn send(e: &Engine, channel: ObjectId, payload: Payload<'_>) -> Result<(), Refusal> {
    let data = match payload {
        Payload::Text(v) => Ok(text(e, v)),
        Payload::Bytes(v) => Err(e.js_bytes(v).ok_or_else(|| {
            errors::type_error("sendBinary takes an ArrayBuffer or a view of one")
        })?),
    };
    let hub = hub(e);
    let mut st = hub.st.borrow_mut();
    let now = st.now(e);
    let Some(&(obj, id)) = st.channels.get(&channel) else {
        return Err(Refusal::not_open());
    };
    let Some(conn) = st.conns.get_mut(&obj).filter(|c| !c.closed) else {
        return Err(Refusal::not_open());
    };
    let mut dc = conn.pc.data_channel(id).ok_or_else(Refusal::not_open)?;
    match data {
        Ok(s) => dc.send_text(now, s)?,
        Err(bytes) => dc.send(now, BytesMut::from(bytes.as_slice()))?,
    }
    drop(st);
    kick(e, obj);
    Ok(())
}

pub(crate) fn close_channel(e: &Engine, channel: ObjectId) {
    let hub = hub(e);
    let mut st = hub.st.borrow_mut();
    let Some(&(obj, id)) = st.channels.get(&channel) else {
        return;
    };
    let Some(conn) = st.conns.get_mut(&obj).filter(|c| !c.closed) else {
        return;
    };
    let Some(mut dc) = conn.pc.data_channel(id) else {
        return;
    };
    let _ = dc.close();
    drop(st);
    let state = e.untrack(|| e.get(channel, DataChannel::READY_STATE)).ok();
    if state.as_ref().is_some_and(|s| s.as_str() != "closed") {
        let _ = e.set_internal(channel, DataChannel::READY_STATE, Atom::from("closing"));
    }
    kick(e, obj);
}

/// Closes `obj` as W3C `close()` does: what `rtc` has to tell the other
/// end goes out, then its deadline and its sockets go, and its states and
/// channels read closed without a signal of their own.
pub(crate) fn close(e: &Engine, obj: ObjectId) {
    let hub = hub(e);
    let mut st = hub.st.borrow_mut();
    let Ok(conn) = st.conn(e, obj) else {
        return;
    };
    if conn.closed {
        return;
    }
    let channels: Vec<ObjectId> = conn.channels.values().copied().collect();
    let had_sctp = conn.sctp != Sctp::None;
    if had_sctp {
        conn.sctp = Sctp::Closed;
    }
    let sends = shut(conn);
    drop(st);
    deliver(e, obj, sends);
    let hub = self::hub(e);
    let mut st = hub.st.borrow_mut();
    st.routes.retain(|_, o| *o != obj);
    drop(st);
    for (p, s) in [
        (PeerConnection::SIGNALING_STATE, "closed"),
        (PeerConnection::ICE_CONNECTION_STATE, "closed"),
        (PeerConnection::CONNECTION_STATE, "closed"),
    ] {
        set_text(e, obj, p, s);
    }
    if had_sctp {
        set_text(e, obj, PeerConnection::SCTP_STATE, Sctp::Closed.as_str());
    }
    media::closed(e, obj);
    for c in channels {
        if e.is_alive(c) {
            let _ = e.set_internal(c, DataChannel::READY_STATE, Atom::from("closed"));
        }
    }
}

/// Closes `rtc`'s connection, stops what drives it, and gives back the
/// datagrams it sends as it goes.
fn shut(conn: &mut Conn) -> Vec<TaggedBytesMut> {
    let _ = conn.pc.close();
    conn.closed = true;
    let mut sends = Vec::new();
    while let Some(w) = conn.pc.poll_write() {
        sends.push(w);
    }
    while conn.pc.poll_event().is_some() {}
    while conn.pc.poll_read().is_some() {}
    conn.settles.clear();
    conn.inbox.clear();
    sends
}

fn stop(e: &Engine, conn: &mut Conn) {
    media::halt(e, &mut conn.media);
    if let Some((id, _)) = conn.timer.take() {
        e.cancel_call(id);
    }
    if let Some(endpoints) = conn.endpoints.take() {
        endpoints.stop();
    }
}

/// What the engine does as objects go: a connection that goes is closed
/// (the other end hears of it) and lets go of its sockets.
pub(crate) fn destroyed(e: &Engine, objs: &[ObjectId]) {
    let hub = hub(e);
    for obj in objs {
        let mut st = hub.st.borrow_mut();
        st.channels.remove(obj);
        let Some(mut conn) = st.conns.remove(obj) else {
            continue;
        };
        st.routes.retain(|_, o| o != obj);
        let sends = if conn.closed {
            Vec::new()
        } else {
            shut(&mut conn)
        };
        drop(st);
        send_out(e, &mut conn, sends);
        stop(e, &mut conn);
    }
}

/// Sends the datagrams `obj` gave out after a close, then stops it.
fn deliver(e: &Engine, obj: ObjectId, sends: Vec<TaggedBytesMut>) {
    let hub = hub(e);
    let mut st = hub.st.borrow_mut();
    let Some(mut conn) = st.conns.remove(&obj) else {
        return;
    };
    drop(st);
    send_out(e, &mut conn, sends);
    stop(e, &mut conn);
    hub.st.borrow_mut().conns.insert(obj, conn);
}

/// Puts each datagram on its way: through `conn`'s sockets, or into the
/// inbox of the memory network's host it is addressed to.
fn send_out(e: &Engine, conn: &mut Conn, sends: Vec<TaggedBytesMut>) {
    if sends.is_empty() {
        return;
    }
    if let Some(endpoints) = &conn.endpoints
        && endpoints.is_udp()
    {
        for w in sends {
            endpoints.send(w.transport.local_addr, w.transport.peer_addr, &w.message);
        }
        return;
    }
    let hub = hub(e);
    let mut woken = Vec::new();
    {
        let mut st = hub.st.borrow_mut();
        for w in sends {
            let Some(&to) = st.routes.get(&w.transport.peer_addr) else {
                continue;
            };
            if let Some(dest) = st.conns.get_mut(&to).filter(|c| !c.closed) {
                dest.inbox.push_back(Datagram {
                    local: w.transport.peer_addr,
                    peer: w.transport.local_addr,
                    data: w.message,
                });
                woken.push(to);
            }
        }
    }
    woken.dedup();
    for to in woken {
        kick(e, to);
    }
}

/// Datagrams a socket's thread queued for `obj` arrived.
pub(crate) fn arrived(e: &Engine, obj: ObjectId) {
    kick(e, obj);
}

/// One drive of `obj`: see the module's documentation.
pub(crate) fn drive(e: &Engine, obj: ObjectId) {
    let hub = hub(e);
    let mut tells = Vec::new();
    let sends;
    {
        let mut st = hub.st.borrow_mut();
        let now_t = e.now();
        let now = st.instant(e, now_t);
        let network = st.network.clone();
        let State {
            conns,
            routes,
            hosts,
            ..
        } = &mut *st;
        let Some(conn) = conns.get_mut(&obj) else {
            return;
        };
        conn.kicked = false;
        if conn.closed {
            return;
        }
        if conn.timer.is_some_and(|(_, t)| t <= now_t) {
            conn.timer = None;
        }
        let mut inbound: Vec<Datagram> = conn.inbox.drain(..).collect();
        if let Some(endpoints) = &conn.endpoints {
            endpoints.take(&mut inbound);
        }
        for d in inbound {
            let _ = conn.pc.handle_read(TaggedBytesMut {
                now,
                transport: TransportContext {
                    local_addr: d.local,
                    peer_addr: d.peer,
                    ecn: None,
                    transport_protocol: TransportProtocol::UDP,
                },
                message: d.data,
            });
        }
        if conn.pc.poll_timeout().is_some_and(|due| due <= now) {
            let _ = conn.pc.handle_timeout(now);
        }
        // What `rtc` tells by no event, before what it does: a page reads
        // the transport in the handlers of the signaling state and of
        // the channels it carries, and when the request that made it
        // settles.
        conn.sctp = conn.sctp.after(conn.pc.sctp().map(|s| s.state()));
        tells.push(Tell::State(
            PeerConnection::SCTP_STATE,
            conn.sctp.as_str().into(),
        ));
        let mut out = Vec::new();
        pump(conn, &mut tells, &mut out);
        // What the descriptions did to the transceivers, and the tracks
        // they announce, before the request that applied them settles.
        if std::mem::take(&mut conn.media.dirty) {
            tells.push(Tell::Media);
        }
        tells.extend(conn.settles.drain(..).map(Tell::Settle));
        if conn.gather {
            conn.gather = false;
            conn.gathered = true;
            tells.push(Tell::State(
                PeerConnection::ICE_GATHERING_STATE,
                "gathering".into(),
            ));
            match net::open(&network, e, obj, routes, hosts) {
                Ok(endpoints) => {
                    for addr in endpoints.addrs() {
                        if let Ok(init) = net::host_candidate(addr) {
                            let _ = conn.pc.add_local_candidate(init);
                        }
                    }
                    conn.endpoints = Some(endpoints);
                }
                Err(err) => {
                    eprintln!("Ljos.WebRtc: no socket for a host candidate: {err}");
                }
            }
            // The end of gathering: `rtc` reads the empty candidate so.
            let _ = conn.pc.add_local_candidate(RTCIceCandidateInit::default());
            pump(conn, &mut tells, &mut out);
        }
        if std::mem::take(&mut conn.media.dirty) {
            tells.push(Tell::Media);
        }
        media::dispatch(e, obj, &mut conn.media);
        sends = out;
        let ids: Vec<(RTCDataChannelId, ObjectId)> =
            conn.channels.iter().map(|(i, o)| (*i, *o)).collect();
        for (id, channel) in ids {
            if let Some(dc) = conn.pc.data_channel(id) {
                let buffered = i32::try_from(dc.outstanding_bytes()).unwrap_or(i32::MAX);
                let sid = dc.stream_id().map_or(-1, i32::from);
                tells.push(Tell::Channel(channel, buffered, sid));
            }
        }
        // The next deadline.
        let next = conn.pc.poll_timeout().map(|i| {
            let mut t = st_time(now, now_t, i);
            if t <= now_t {
                // Already due and not taken: a millisecond later, not a spin.
                t = now_t.saturating_add(Duration::from_millis(1));
            }
            t
        });
        match (conn.timer, next) {
            (Some((_, at)), Some(t)) if at == t => {}
            (old, next) => {
                if let Some((id, _)) = old {
                    e.cancel_call(id);
                }
                conn.timer = next.map(|t| (e.call_at(t, move |e| drive(e, obj)), t));
            }
        }
    }
    {
        let mut st = hub.st.borrow_mut();
        if let Some(mut conn) = st.conns.remove(&obj) {
            drop(st);
            send_out(e, &mut conn, sends);
            hub.st.borrow_mut().conns.insert(obj, conn);
        }
    }
    tells.push(Tell::Description);
    tell(e, obj, tells);
}

/// The Engine time of `i`, given that `now` is `now_t`: rounded up to the
/// microsecond, so a timer that fires then hands `rtc` an instant at or
/// past its deadline.
fn st_time(now: Instant, now_t: Time, i: Instant) -> Time {
    if i <= now {
        return now_t;
    }
    let micros = (i - now).as_nanos().div_ceil(1000);
    now_t.saturating_add(Duration::from_micros(
        u64::try_from(micros).unwrap_or(u64::MAX),
    ))
}

/// Takes out of `rtc` everything it has to say, until it has nothing.
fn pump(conn: &mut Conn, tells: &mut Vec<Tell>, sends: &mut Vec<TaggedBytesMut>) {
    loop {
        let mut any = false;
        while let Some(ev) = conn.pc.poll_event() {
            any = true;
            event(conn, ev, tells);
        }
        while let Some(m) = conn.pc.poll_read() {
            any = true;
            match m.message {
                RTCMessage::DataChannelMessage(id, msg) => tells.push(Tell::Message(id, msg)),
                RTCMessage::RtpPacket(track, packet) => {
                    media::inbound(&mut conn.pc, &mut conn.media, &track, packet);
                }
                _ => {}
            }
        }
        while let Some(w) = conn.pc.poll_write() {
            any = true;
            sends.push(w);
        }
        if !any {
            tell_held(conn, tells);
            return;
        }
    }
}

/// Whether a state `rtc` reports now waits until both descriptions are
/// applied. `rtc`'s answerer starts its ICE checks as the offer is
/// applied, so it would read `checking` and `connecting` before it has
/// answered; Chromium's leaves `new` only once both descriptions are,
/// as an answerer has nothing to check with before its answer (W3C
/// WebRTC §4.3.3, `features/webrtc/media-tracks.feature`). An end is
/// told at once.
fn hold(conn: &Conn, ends: bool) -> bool {
    !ends && (conn.pc.local_description().is_none() || conn.pc.remote_description().is_none())
}

/// Tells the states held back, once both descriptions are applied.
fn tell_held(conn: &mut Conn, tells: &mut Vec<Tell>) {
    if hold(conn, false) {
        return;
    }
    if let Some(s) = conn.held_ice.take() {
        tells.push(Tell::State(PeerConnection::ICE_CONNECTION_STATE, s));
    }
    if let Some(s) = conn.held_connection.take() {
        tell_connection(conn, s, tells);
    }
}

fn tell_connection(conn: &mut Conn, s: RTCPeerConnectionState, tells: &mut Vec<Tell>) {
    conn.media.connected = s == RTCPeerConnectionState::Connected;
    conn.media.dirty = true;
    let sctp = conn.sctp.with_connection(s);
    if sctp != conn.sctp {
        conn.sctp = sctp;
        tells.push(Tell::State(
            PeerConnection::SCTP_STATE,
            sctp.as_str().into(),
        ));
    }
    tells.push(Tell::State(PeerConnection::CONNECTION_STATE, s.to_string()));
}

fn event(conn: &mut Conn, ev: RTCPeerConnectionEvent, tells: &mut Vec<Tell>) {
    use RTCPeerConnectionEvent as E;
    match ev {
        E::OnNegotiationNeededEvent => tells.push(Tell::NegotiationNeeded),
        E::OnIceCandidateEvent(c) => {
            if let Ok(mut init) = c.candidate.to_json() {
                // `rtc` leaves the mid empty; a browser's candidate names
                // the media section it is for, the first one here, as
                // every section is bundled on one transport.
                let mid = first_mid(conn.pc.local_description().as_ref());
                if init.sdp_mid.as_deref().is_none_or(str::is_empty) {
                    init.sdp_mid = mid;
                }
                if init.username_fragment.is_none() {
                    init.username_fragment = conn
                        .pc
                        .local_description()
                        .as_ref()
                        .and_then(|d| sdp_attribute(&d.sdp, "ice-ufrag"));
                }
                tells.push(Tell::Candidate(Some(init)));
            }
        }
        E::OnIceCandidateErrorEvent(_) => {}
        E::OnSignalingStateChangeEvent(s) => {
            tells.push(Tell::State(PeerConnection::SIGNALING_STATE, s.to_string()));
        }
        E::OnIceConnectionStateChangeEvent(s) => {
            let s = s.to_string();
            if hold(conn, matches!(s.as_str(), "failed" | "closed")) {
                conn.held_ice = Some(s);
            } else {
                // A newer state follows the ones held, never comes first.
                tell_held(conn, tells);
                conn.held_ice = None;
                tells.push(Tell::State(PeerConnection::ICE_CONNECTION_STATE, s));
            }
        }
        E::OnIceGatheringStateChangeEvent(s) => {
            let s = s.to_string();
            let complete = s == "complete";
            tells.push(Tell::State(PeerConnection::ICE_GATHERING_STATE, s));
            if complete {
                tells.push(Tell::Candidate(None));
            }
        }
        E::OnConnectionStateChangeEvent(s) => {
            let ends = matches!(
                s,
                RTCPeerConnectionState::Failed | RTCPeerConnectionState::Closed
            );
            if hold(conn, ends) {
                conn.held_connection = Some(s);
            } else {
                tell_held(conn, tells);
                conn.held_connection = None;
                tell_connection(conn, s, tells);
            }
        }
        E::OnDataChannel(dc) => match dc {
            RTCDataChannelEvent::OnOpen(id) => {
                let info = if conn.channels.contains_key(&id) {
                    None
                } else {
                    conn.pc.data_channel(id).map(|dc| info_of(&dc))
                };
                tells.push(Tell::Open(id, info));
            }
            RTCDataChannelEvent::OnError(id) => tells.push(Tell::ChannelError(id)),
            RTCDataChannelEvent::OnClosing(id) => {
                tells.push(Tell::ChannelState(id, "closing", "closing"));
            }
            RTCDataChannelEvent::OnClose(id) => {
                tells.push(Tell::ChannelState(id, "closed", "closed"));
            }
            RTCDataChannelEvent::OnBufferedAmountLow(id) => tells.push(Tell::BufferedLow(id)),
            _ => {}
        },
        _ => {}
    }
}

/// Tells QML what a drive found, with the hub let go.
fn tell(e: &Engine, obj: ObjectId, tells: Vec<Tell>) {
    let channel_of = |id: RTCDataChannelId| {
        hub(e)
            .st
            .borrow()
            .conns
            .get(&obj)
            .and_then(|c| c.channels.get(&id).copied())
    };
    for t in tells {
        if !e.is_alive(obj) {
            return;
        }
        match t {
            Tell::State(p, s) => set_text(e, obj, p, &s),
            Tell::Description => descriptions(e, obj),
            Tell::Media => media::sync(e, obj),
            Tell::NegotiationNeeded => {
                let _ = e.emit_by_name(obj, "negotiationNeeded", &[]);
            }
            Tell::Candidate(c) => {
                let v = c.map_or(Value::Null, |c| candidate_value(&c));
                let _ = e.emit_by_name(obj, "iceCandidate", &[v]);
            }
            Tell::Open(id, info) => {
                let channel = match (channel_of(id), info) {
                    (Some(c), _) => c,
                    (None, Some(info)) => {
                        let Ok(c) = make_channel(e, obj, &info, "open") else {
                            continue;
                        };
                        let hub = hub(e);
                        let mut st = hub.st.borrow_mut();
                        if let Some(conn) = st.conns.get_mut(&obj) {
                            conn.channels.insert(id, c);
                        }
                        st.channels.insert(c, (obj, id));
                        drop(st);
                        let _ = e.emit_by_name(obj, "dataChannel", &[Value::Object(c)]);
                        c
                    }
                    (None, None) => continue,
                };
                if e.is_alive(channel) {
                    let _ = e.set_internal(channel, DataChannel::READY_STATE, Atom::from("open"));
                    let _ = e.emit_by_name(channel, "opened", &[]);
                }
            }
            Tell::ChannelState(id, state, signal) => {
                if let Some(c) = channel_of(id).filter(|c| e.is_alive(*c)) {
                    let _ = e.set_internal(c, DataChannel::READY_STATE, Atom::from(state));
                    let _ = e.emit_by_name(c, signal, &[]);
                }
            }
            Tell::BufferedLow(id) => {
                if let Some(c) = channel_of(id).filter(|c| e.is_alive(*c)) {
                    let _ = e.emit_by_name(c, "bufferedAmountLow", &[]);
                }
            }
            Tell::ChannelError(id) => {
                if let Some(c) = channel_of(id).filter(|c| e.is_alive(*c)) {
                    let _ = e.emit_by_name(
                        c,
                        "error",
                        &[
                            Value::String(Atom::from("OperationError")),
                            Value::String(Atom::from("the channel failed")),
                        ],
                    );
                }
            }
            Tell::Message(id, msg) => {
                if let Some(c) = channel_of(id).filter(|c| e.is_alive(*c)) {
                    let data = if msg.is_string {
                        Value::String(Atom::from(String::from_utf8_lossy(&msg.data).as_ref()))
                    } else {
                        let Some(buffer) = e.js_array_buffer(msg.data.to_vec()) else {
                            continue;
                        };
                        buffer
                    };
                    let _ = e.emit_by_name(c, "message", &[data, Value::Bool(!msg.is_string)]);
                }
            }
            Tell::Channel(c, buffered, sid) => {
                if e.is_alive(c) {
                    set_int(e, c, DataChannel::BUFFERED_AMOUNT, buffered);
                    set_int(e, c, DataChannel::ID, sid);
                }
            }
            Tell::Settle(Settle::Resolved(id, v)) => {
                let _ = e.emit_by_name(obj, "resolved", &[Value::Int(id), v]);
            }
            Tell::Settle(Settle::Rejected(id, r)) => {
                let _ = e.emit_by_name(
                    obj,
                    "rejected",
                    &[
                        Value::Int(id),
                        Value::String(Atom::from(r.name)),
                        Value::String(Atom::from(r.message.as_str())),
                    ],
                );
            }
        }
    }
}

/// The descriptions and what they say of trickling, as `rtc` now has them.
fn descriptions(e: &Engine, obj: ObjectId) {
    let hub = hub(e);
    let st = hub.st.borrow();
    let Some(conn) = st.conns.get(&obj) else {
        return;
    };
    let pc = &conn.pc;
    let values = [
        (
            PeerConnection::LOCAL_DESCRIPTION,
            opt_description(pc.local_description().as_ref()),
        ),
        (
            PeerConnection::REMOTE_DESCRIPTION,
            opt_description(pc.remote_description()),
        ),
        (
            PeerConnection::CURRENT_LOCAL_DESCRIPTION,
            opt_description(pc.current_local_description().as_ref()),
        ),
        (
            PeerConnection::PENDING_LOCAL_DESCRIPTION,
            opt_description(pc.pending_local_description().as_ref()),
        ),
        (
            PeerConnection::CURRENT_REMOTE_DESCRIPTION,
            opt_description(pc.current_remote_description()),
        ),
        (
            PeerConnection::PENDING_REMOTE_DESCRIPTION,
            opt_description(pc.pending_remote_description()),
        ),
    ];
    let trickle = pc.can_trickle_ice_candidates().unwrap_or(false);
    drop(st);
    for (p, v) in values {
        let same = e
            .untrack(|| e.get(obj, p))
            .is_ok_and(|old| same_description(&old, &v));
        if !same {
            let _ = e.set_internal(obj, p, v);
        }
    }
    if e.untrack(|| e.get(obj, PeerConnection::CAN_TRICKLE_ICE_CANDIDATES)) != Ok(trickle) {
        let _ = e.set_internal(obj, PeerConnection::CAN_TRICKLE_ICE_CANDIDATES, trickle);
    }
}

/// Whether two descriptions are the same, so a property is written only
/// when it changed: a new map each drive would tell every binding anew.
fn same_description(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Map(x), Value::Map(y)) => x == y,
        _ => false,
    }
}

pub(crate) fn set_text(e: &Engine, obj: ObjectId, p: Prop<Atom>, s: &str) {
    if e.untrack(|| e.get(obj, p))
        .is_ok_and(|old| old.as_str() == s)
    {
        return;
    }
    let _ = e.set_internal(obj, p, Atom::from(s));
}

pub(crate) fn set_int(e: &Engine, obj: ObjectId, p: Prop<i32>, v: i32) {
    if e.untrack(|| e.get(obj, p)) == Ok(v) {
        return;
    }
    let _ = e.set_internal(obj, p, v);
}

fn opt_description(d: Option<&RTCSessionDescription>) -> Value {
    d.map_or(Value::Null, description_value)
}

/// `{type, sdp}`, as `RTCSessionDescriptionInit` is in a browser.
fn description_value(d: &RTCSessionDescription) -> Value {
    Value::Map(Arc::new(vec![
        (
            Atom::from("type"),
            Value::String(Atom::from(d.sdp_type.to_string().as_str())),
        ),
        (Atom::from("sdp"), Value::String(Atom::from(d.sdp.as_str()))),
    ]))
}

fn candidate_value(c: &RTCIceCandidateInit) -> Value {
    let opt_text = |s: &Option<String>| {
        s.as_deref()
            .map_or(Value::Null, |s| Value::String(Atom::from(s)))
    };
    Value::Map(Arc::new(vec![
        (
            Atom::from("candidate"),
            Value::String(Atom::from(c.candidate.as_str())),
        ),
        (Atom::from("sdpMid"), opt_text(&c.sdp_mid)),
        (
            Atom::from("sdpMLineIndex"),
            c.sdp_mline_index
                .map_or(Value::Null, |i| Value::Int(i32::from(i))),
        ),
        (
            Atom::from("usernameFragment"),
            opt_text(&c.username_fragment),
        ),
    ]))
}

fn first_mid(d: Option<&RTCSessionDescription>) -> Option<String> {
    d.and_then(|d| sdp_attribute(&d.sdp, "mid"))
}

/// The value of the first `a=<name>:` line of `sdp`.
fn sdp_attribute(sdp: &str, name: &str) -> Option<String> {
    let prefix = format!("a={name}:");
    sdp.lines().find_map(|l| {
        l.trim_end()
            .strip_prefix(prefix.as_str())
            .map(str::to_string)
    })
}

/// A member of an object from a script, or of a map.
pub(crate) fn member(e: &Engine, v: &Value, key: &str) -> Option<Value> {
    match v {
        Value::Map(fields) => fields
            .iter()
            .find(|(k, _)| k.as_str() == key)
            .map(|(_, v)| v.clone()),
        Value::Js(_) => e.js_member(v, key),
        _ => None,
    }
    .filter(|v| !matches!(v, Value::Undefined | Value::Null))
}

pub(crate) fn text(e: &Engine, v: &Value) -> String {
    match v {
        Value::Undefined | Value::Null => String::new(),
        Value::String(s) => s.to_string(),
        Value::Js(_) => e.js_text(v).unwrap_or_default(),
        other => other.to_js_string().to_string(),
    }
}

/// `{type, sdp}` from a script; `None` for null or undefined, or an
/// object whose `type` is missing (the implicit description).
fn parse_description(e: &Engine, v: &Value) -> Result<Option<RTCSessionDescription>, Refusal> {
    if matches!(v, Value::Undefined | Value::Null) {
        return Ok(None);
    }
    let Some(kind) = member(e, v, "type").map(|t| text(e, &t)) else {
        return Ok(None);
    };
    let sdp = member(e, v, "sdp").map(|s| text(e, &s)).unwrap_or_default();
    let d = match kind.as_str() {
        "offer" => RTCSessionDescription::offer(sdp),
        "answer" => RTCSessionDescription::answer(sdp),
        "pranswer" => RTCSessionDescription::pranswer(sdp),
        "rollback" => RTCSessionDescription::rollback(Some(sdp)),
        other => {
            return Err(errors::type_error(format!(
                "\"{other}\" is not a description's type"
            )));
        }
    };
    d.map(Some).map_err(|err| errors::syntax(err.to_string()))
}

/// An `RTCIceCandidateInit` from a script; `None` for the end of
/// candidates.
fn parse_candidate(e: &Engine, v: &Value) -> Result<Option<RTCIceCandidateInit>, Refusal> {
    if matches!(v, Value::Undefined | Value::Null) {
        return Ok(None);
    }
    let candidate = member(e, v, "candidate")
        .map(|c| text(e, &c))
        .unwrap_or_default();
    if candidate.is_empty() {
        return Ok(None);
    }
    let mid = member(e, v, "sdpMid").map(|m| text(e, &m));
    let index = member(e, v, "sdpMLineIndex")
        .and_then(|i| i.as_number())
        .filter(|n| n.fract() == 0.0 && (0.0..=f64::from(u16::MAX)).contains(n))
        .map(|n| n as u16);
    if mid.is_none() && index.is_none() {
        return Err(errors::type_error(
            "a candidate needs sdpMid or sdpMLineIndex",
        ));
    }
    Ok(Some(RTCIceCandidateInit {
        candidate,
        sdp_mid: mid,
        sdp_mline_index: index,
        username_fragment: member(e, v, "usernameFragment").map(|u| text(e, &u)),
        url: None,
    }))
}

/// An `RTCDataChannelInit` from a script.
fn channel_init(e: &Engine, v: &Value) -> Result<RTCDataChannelInit, Refusal> {
    let mut init = RTCDataChannelInit::default();
    let number = |key: &str| member(e, v, key).map(|n| n.to_number());
    let u16_of = |key: &str| -> Result<Option<u16>, Refusal> {
        number(key)
            .map(|n| {
                if (0.0..=f64::from(u16::MAX)).contains(&n) {
                    Ok(n as u16)
                } else {
                    Err(errors::type_error(format!("{key} is out of range")))
                }
            })
            .transpose()
    };
    if let Some(o) = member(e, v, "ordered") {
        init.ordered = o.to_boolean();
    }
    init.max_packet_life_time = u16_of("maxPacketLifeTime")?;
    init.max_retransmits = u16_of("maxRetransmits")?;
    if let Some(p) = member(e, v, "protocol") {
        init.protocol = text(e, &p);
    }
    if member(e, v, "negotiated").is_some_and(|n| n.to_boolean()) {
        init.negotiated = Some(
            u16_of("id")?.ok_or_else(|| errors::type_error("a negotiated channel needs an id"))?,
        );
    }
    Ok(init)
}
