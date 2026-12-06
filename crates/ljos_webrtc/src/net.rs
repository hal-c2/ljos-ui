//! What carries a connection's datagrams: UDP sockets, or a network inside
//! the application for tests and scenarios on a virtual clock.
//!
//! A UDP endpoint is one bound socket per host candidate, so the address a
//! datagram arrived at is the candidate's exactly. Each socket has a thread
//! that blocks in `recv_from` and queues what arrives; the first datagram
//! into an empty queue posts one job to the Engine thread, which drives
//! the connection. Nothing polls: an idle socket's thread sleeps in the
//! kernel, and the Engine hears of nothing until a datagram comes.

use std::collections::{HashMap, VecDeque};
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use bytes::BytesMut;
use ljos_engine::{Engine, ObjectId};
use ljos_platform::Platform;
use rtc::peer_connection::transport::{
    CandidateConfig, CandidateHostConfig, RTCIceCandidate, RTCIceCandidateInit,
};

/// What connections made from then on are carried over (see
/// [`set_network`](crate::set_network)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Network {
    /// UDP, with one host candidate for each of `addresses`; when it is
    /// empty, the loopback address and the IPv4 address the default route
    /// leaves from.
    Udp { addresses: Vec<IpAddr> },
    /// A network inside the application: each connection is a host of
    /// TEST-NET-1 (RFC 5737), and a datagram goes straight to the
    /// connection it is addressed to, on the Engine thread. It reaches no
    /// other process, and it keeps time with the Engine's clock, so a
    /// virtual clock drives both ends.
    Memory,
}

impl Default for Network {
    fn default() -> Self {
        Network::Udp {
            addresses: Vec::new(),
        }
    }
}

pub(crate) struct Datagram {
    /// The address it arrived at.
    pub local: SocketAddr,
    pub peer: SocketAddr,
    pub data: BytesMut,
}

/// The most datagrams a socket keeps for the Engine thread; past that it
/// drops them, as a full socket buffer does. SCTP sends again what is lost.
const QUEUE: usize = 512;

/// The largest datagram read: the most a UDP payload can be.
const DATAGRAM: usize = 65_535;

pub(crate) enum Endpoints {
    Memory(Vec<SocketAddr>),
    Udp(Vec<Socket>),
}

pub(crate) struct Socket {
    socket: Arc<UdpSocket>,
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    queue: Arc<Mutex<VecDeque<Datagram>>>,
    thread: Option<JoinHandle<()>>,
}

/// The endpoints of connection `obj`, with `routes` and `hosts` the memory
/// network's.
pub(crate) fn open(
    network: &Network,
    e: &Engine,
    obj: ObjectId,
    routes: &mut HashMap<SocketAddr, ObjectId>,
    hosts: &mut u32,
) -> io::Result<Endpoints> {
    match network {
        Network::Memory => {
            *hosts += 1;
            let n = *hosts;
            // 192.0.2.1 to .254, then the next port: distinct for as many
            // connections as an application makes.
            let host = u8::try_from(n % 254 + 1).unwrap_or(1);
            let port = 10_000u16.wrapping_add(u16::try_from(n / 254).unwrap_or(0));
            let addr = SocketAddr::from((Ipv4Addr::new(192, 0, 2, host), port));
            routes.insert(addr, obj);
            Ok(Endpoints::Memory(vec![addr]))
        }
        Network::Udp { addresses } => {
            let addresses = if addresses.is_empty() {
                let mut found = vec![IpAddr::V4(Ipv4Addr::LOCALHOST)];
                if let Some(routed) = routed_v4() {
                    found.push(routed);
                }
                found
            } else {
                addresses.clone()
            };
            let mut sockets = Vec::new();
            let mut last = None;
            for ip in addresses {
                match Socket::bind(e, obj, ip) {
                    Ok(s) => sockets.push(s),
                    Err(err) => last = Some(err),
                }
            }
            match (sockets.is_empty(), last) {
                (true, Some(err)) => Err(err),
                _ => Ok(Endpoints::Udp(sockets)),
            }
        }
    }
}

/// The IPv4 address datagrams to the world leave from. Connecting a UDP
/// socket only chooses a route; nothing is sent.
fn routed_v4() -> Option<IpAddr> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    s.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_unspecified() && !ip.is_loopback()).then_some(ip)
}

impl Socket {
    fn bind(e: &Engine, obj: ObjectId, ip: IpAddr) -> io::Result<Socket> {
        let socket = Arc::new(UdpSocket::bind((ip, 0))?);
        let addr = socket.local_addr()?;
        let stop = Arc::new(AtomicBool::new(false));
        let queue = Arc::new(Mutex::new(VecDeque::new()));
        let post = Platform::of(e).poster();
        let thread = {
            let (socket, stop, queue) = (socket.clone(), stop.clone(), queue.clone());
            std::thread::Builder::new()
                .name("ljos-webrtc-udp".into())
                .spawn(move || {
                    let mut buf = vec![0u8; DATAGRAM];
                    loop {
                        let got = socket.recv_from(&mut buf);
                        if stop.load(Ordering::Acquire) {
                            return;
                        }
                        let Ok((n, peer)) = got else {
                            // An ICMP error a send earned (a port nobody
                            // listens on) ends one read, not the socket.
                            continue;
                        };
                        let first = {
                            let mut q = queue.lock().unwrap_or_else(|p| p.into_inner());
                            if q.len() >= QUEUE {
                                continue;
                            }
                            q.push_back(Datagram {
                                local: addr,
                                peer,
                                data: BytesMut::from(&buf[..n]),
                            });
                            q.len() == 1
                        };
                        if first {
                            post.send(move |e| crate::driver::arrived(e, obj));
                        }
                    }
                })?
        };
        Ok(Socket {
            socket,
            addr,
            stop,
            queue,
            thread: Some(thread),
        })
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::Release);
        // Wakes the thread out of `recv_from`: an empty datagram to itself.
        let _ = self.socket.send_to(&[], self.addr);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Socket {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Endpoints {
    pub(crate) fn is_udp(&self) -> bool {
        matches!(self, Endpoints::Udp(_))
    }

    pub(crate) fn addrs(&self) -> Vec<SocketAddr> {
        match self {
            Endpoints::Memory(a) => a.clone(),
            Endpoints::Udp(s) => s.iter().map(|s| s.addr).collect(),
        }
    }

    /// Sends `data` from the socket bound to `local`.
    pub(crate) fn send(&self, local: SocketAddr, peer: SocketAddr, data: &[u8]) {
        if let Endpoints::Udp(sockets) = self
            && let Some(s) = sockets.iter().find(|s| s.addr == local)
        {
            // A datagram that cannot go is one lost on the wire: ICE and
            // SCTP are made for that.
            let _ = s.socket.send_to(data, peer);
        }
    }

    /// Moves what the sockets' threads queued into `into`.
    pub(crate) fn take(&self, into: &mut Vec<Datagram>) {
        if let Endpoints::Udp(sockets) = self {
            for s in sockets {
                let mut q = s.queue.lock().unwrap_or_else(|p| p.into_inner());
                into.extend(q.drain(..));
            }
        }
    }

    pub(crate) fn stop(self) {
        // Each socket stops as it drops.
        drop(self);
    }
}

/// The candidate `init` for a host candidate at `addr`.
pub(crate) fn host_candidate(
    addr: SocketAddr,
) -> Result<RTCIceCandidateInit, rtc::shared::error::Error> {
    let candidate = CandidateHostConfig {
        base_config: CandidateConfig {
            network: "udp".to_owned(),
            address: addr.ip().to_string(),
            port: addr.port(),
            component: 1,
            ..Default::default()
        },
        ..Default::default()
    }
    .new_candidate_host()?;
    RTCIceCandidate::from(&candidate).to_json()
}
