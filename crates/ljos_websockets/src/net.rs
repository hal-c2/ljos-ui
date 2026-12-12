//! The connections themselves, off the Engine thread.
//!
//! Every connection of the process is a task on one tokio runtime with
//! one thread, made the first time a socket opens. That thread sleeps in
//! the kernel until a socket has news or the Engine thread has something
//! to send, so an idle connection costs no CPU. What arrives goes to the
//! Engine thread through its inbox ([`UiHandle::send_async`]): a socket
//! that talks faster than the application reads waits for room, and the
//! peer feels it as TCP back-pressure, so nothing piles up unbounded.

use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use futures::{SinkExt, StreamExt};
use ljos_engine::Engine;
use ljos_platform::Job;
use ljos_runtime::UiHandle;
use rustls::pki_types::ServerName;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot};
use tokio::task::AbortHandle;
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::error::{ProtocolError, SubProtocolError};
use tokio_tungstenite::tungstenite::handshake::client::{Request, Response, generate_request};
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::handshake::machine::TryParse;
use tokio_tungstenite::tungstenite::http::{HeaderValue, StatusCode};
use tokio_tungstenite::tungstenite::protocol::Role;
use tokio_tungstenite::tungstenite::{self, Message};

use crate::Network;

/// How long a closing connection may take to finish: what it was writing,
/// its close frame and the other end's answer, before it is let go.
const CLOSE_WAIT: Duration = Duration::from_secs(2);

/// Bytes of messages a connection may hold that its peer has not taken
/// yet. A peer that stops reading would otherwise have the application's
/// sends pile up without end; past this, a send is refused at once rather
/// than held, as the Engine thread never waits on a socket.
const OUTBOX_BUDGET: usize = 16 << 20;

/// What each queued message costs against [`OUTBOX_BUDGET`] besides its
/// bytes: its place in the queue, so that empty messages a peer never
/// takes cannot pile up without end either.
const MESSAGE_COST: usize = 64;

/// Bytes of the server's handshake response read before it is given up
/// on: a server that never ends its headers would otherwise grow the
/// buffer without end. tungstenite's own client allows as much. Each read
/// asks for no more than the room left, so the head never passes it.
const HANDSHAKE_BUDGET: usize = 64 << 10;

/// What the Engine thread hands a connection.
pub(crate) enum Out {
    Text(String),
    Binary(Vec<u8>),
    Ping(Vec<u8>),
}

impl Out {
    fn len(&self) -> usize {
        match self {
            Out::Text(t) => t.len(),
            Out::Binary(b) | Out::Ping(b) => b.len(),
        }
    }

    /// What it holds of [`OUTBOX_BUDGET`] while it waits.
    fn cost(&self) -> usize {
        self.len() + MESSAGE_COST
    }
}

/// Why the Engine thread's message was not queued.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    /// The connection has ended.
    Gone,
    /// The peer has not taken what was sent before: more would pass
    /// [`OUTBOX_BUDGET`].
    Full,
}

/// The sending end of a connection, on the Engine thread. Dropping it
/// closes the connection with a close frame, also while a write the peer
/// does not take is under way.
pub(crate) struct Outbox {
    tx: mpsc::UnboundedSender<Out>,
    queued: Arc<AtomicUsize>,
    _stop: oneshot::Sender<()>,
}

impl Outbox {
    /// Queues `out` for the peer. One message is taken whatever its size
    /// when nothing waits, so that no message is too large to send.
    pub(crate) fn send(&self, out: Out) -> Result<(), Refused> {
        let cost = out.cost();
        let queued = self.queued.load(Ordering::Acquire);
        if queued > 0 && queued.saturating_add(cost) > OUTBOX_BUDGET {
            return Err(Refused::Full);
        }
        self.queued.fetch_add(cost, Ordering::AcqRel);
        self.tx.send(out).map_err(|_| {
            self.queued.fetch_sub(cost, Ordering::AcqRel);
            Refused::Gone
        })
    }
}

/// The receiving end of an [`Outbox`], in the connection's task.
struct Queue {
    rx: mpsc::UnboundedReceiver<Out>,
    queued: Arc<AtomicUsize>,
    /// Resolves when the [`Outbox`] is dropped.
    stop: oneshot::Receiver<()>,
}

fn outbox() -> (Outbox, Queue) {
    let (tx, rx) = mpsc::unbounded_channel();
    let (stop_tx, stop) = oneshot::channel();
    let queued = Arc::new(AtomicUsize::new(0));
    (
        Outbox {
            tx,
            queued: Arc::clone(&queued),
            _stop: stop_tx,
        },
        Queue { rx, queued, stop },
    )
}

/// What a connection tells the Engine thread.
pub(crate) enum Event {
    /// Open, with the subprotocol the server chose (empty for none).
    Opened(String),
    Text(String),
    Binary(Vec<u8>),
    /// A pong: how long after the ping it answers, in milliseconds, and
    /// its payload.
    Pong(f64, Vec<u8>),
    /// The connection ended without fault: either end closed it.
    Closed,
    /// It never opened, or broke: what went wrong, said for `errorString`.
    Failed(String),
}

/// Where a connection's news goes, on the Engine thread.
pub(crate) type Deliver = Arc<dyn Fn(&Engine, Event) + Send + Sync>;

/// A connection, as the Engine thread holds it. Dropping `out` closes it
/// with a close frame; `abort` drops it where it stands.
pub(crate) struct Connection {
    pub out: Outbox,
    pub abort: AbortHandle,
}

fn runtime() -> &'static Handle {
    static RUNTIME: OnceLock<Handle> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .enable_time()
            .build()
            .expect("a tokio runtime for WebSocket connections");
        let handle = rt.handle().clone();
        // The thread lives as long as the process: connections come and
        // go, and one asleep in the kernel costs nothing.
        std::thread::Builder::new()
            .name("ljos-websockets".into())
            .spawn(move || rt.block_on(std::future::pending::<()>()))
            .expect("the WebSocket thread");
        handle
    })
}

/// Why a socket of an application without network access did not open:
/// the words a fetch's `NoNetwork` says, for a connection.
fn no_network(url: &str) -> String {
    format!(
        "this application cannot connect to {}: it has no network access",
        ljos_engine::diagnostic_url(url)
    )
}

/// Opens a connection to `url` (ws:// or wss://), asking the server for
/// one of `protocols`, unless `network` says there is none, whose news
/// `deliver` gets on the Engine thread `inbox` belongs to.
pub(crate) fn connect(
    url: String,
    protocols: Vec<String>,
    network: Network,
    inbox: UiHandle<Job>,
    deliver: Deliver,
) -> Connection {
    let (out, queue) = outbox();
    let task = runtime().spawn(async move {
        // Failed on the connection's thread all the same, so that the
        // application hears it as it hears any connection fail: after it
        // was told the socket is connecting.
        let end = match network {
            Network::Real => run(&url, &protocols, queue, &inbox, &deliver).await,
            Network::None => Err(no_network(&url)),
        }
        .unwrap_or_else(Event::Failed);
        tell(&inbox, &deliver, end).await;
    });
    Connection {
        out,
        abort: task.abort_handle(),
    }
}

async fn tell(inbox: &UiHandle<Job>, deliver: &Deliver, event: Event) {
    let deliver = Arc::clone(deliver);
    // An error is a gone engine, and with it whoever was listening.
    let _ = inbox
        .send_async(Box::new(move |e: &Engine| deliver(e, event)))
        .await;
}

/// A connection's bytes, over TCP or over TLS on it.
trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<S: AsyncRead + AsyncWrite + Unpin + Send> Io for S {}

type Ws = tokio_tungstenite::WebSocketStream<Box<dyn Io>>;

/// Opens the connection and carries it until it ends: how it ended, or
/// why it never opened.
async fn run(
    url: &str,
    protocols: &[String],
    queue: Queue,
    inbox: &UiHandle<Job>,
    deliver: &Deliver,
) -> Result<Event, String> {
    let (ws, chosen) = open(url, protocols, &tls()).await?;
    tell(inbox, deliver, Event::Opened(chosen)).await;
    Ok(pump(ws, queue, inbox, deliver).await)
}

/// Connects to `url`, over `tls` for wss://, and makes the opening
/// handshake asking for `protocols`: the open connection and the
/// subprotocol the server chose, or why it did not open.
async fn open(
    url: &str,
    protocols: &[String],
    tls: &tokio_rustls::TlsConnector,
) -> Result<(Ws, String), String> {
    let mut request = url.into_client_request().map_err(|e| e.to_string())?;
    if !protocols.is_empty() {
        let asked = HeaderValue::from_str(&protocols.join(", "))
            .map_err(|_| format!("Not a subprotocol: {}", protocols.join(", ")))?;
        request
            .headers_mut()
            .insert("Sec-WebSocket-Protocol", asked);
    }
    let uri = request.uri().clone();
    let secure = match uri.scheme_str() {
        Some("ws") => false,
        Some("wss") => true,
        _ => return Err(format!("Unsupported WebSocket scheme: {url}")),
    };
    let host = uri
        .host()
        .ok_or_else(|| format!("No host in {url}"))?
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_owned();
    let port = uri.port_u16().unwrap_or(if secure { 443 } else { 80 });
    let tcp = TcpStream::connect((host.as_str(), port))
        .await
        .map_err(|e| e.to_string())?;
    // Messages are small and often answered: Nagle would hold each one
    // back for the peer's acknowledgement of the last.
    let _ = tcp.set_nodelay(true);
    let io: Box<dyn Io> = if secure {
        let name = ServerName::try_from(host).map_err(|e| e.to_string())?;
        Box::new(tls.connect(name, tcp).await.map_err(|e| e.to_string())?)
    } else {
        Box::new(tcp)
    };
    handshake(request, io).await.map_err(handshake_error)
}

/// The opening handshake (RFC 6455 §4.1): the open connection and the
/// subprotocol the server chose, empty for none.
///
/// Made here rather than by tungstenite's client, which fails the
/// connection when the server chooses none of the subprotocols asked for.
/// RFC 6455 lets a server do that (§4.2.2: it then sends no
/// `Sec-WebSocket-Protocol`), and Qt 6.12 opens such a socket with an
/// empty `negotiatedSubprotocol`. A subprotocol the client did not ask for
/// still fails it, as §4.1 asks.
async fn handshake(request: Request, mut io: Box<dyn Io>) -> tungstenite::Result<(Ws, String)> {
    let asked: Vec<String> = request
        .headers()
        .get("Sec-WebSocket-Protocol")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.split(',').map(|p| p.trim().to_owned()).collect())
        .unwrap_or_default();
    let (bytes, key) = generate_request(request)?;
    io.write_all(&bytes).await?;
    io.flush().await?;
    let (response, tail) = read_head(&mut io, Response::try_parse).await?;
    let chosen = verify(response, &derive_accept_key(key.as_bytes()), &asked)?;
    let ws =
        tokio_tungstenite::WebSocketStream::from_partially_read(io, tail, Role::Client, None).await;
    Ok((ws, chosen))
}

/// Reads the server's response head, no more than [`HANDSHAKE_BUDGET`]
/// bytes of it: the response `parse` makes of it, and the bytes the server
/// sent right behind it (its first frames).
async fn read_head<T>(
    io: &mut Box<dyn Io>,
    mut parse: impl FnMut(&[u8]) -> tungstenite::Result<Option<(usize, T)>>,
) -> tungstenite::Result<(T, Vec<u8>)> {
    let mut head = Vec::with_capacity(4096);
    let mut chunk = [0; 4096];
    let (used, response) = loop {
        let room = HANDSHAKE_BUDGET - head.len();
        if room == 0 {
            return Err(tungstenite::Error::AttackAttempt);
        }
        // Not read_buf: it fills all the Vec's spare capacity, which
        // doubles, so one read could carry the head well past the budget.
        let want = room.min(chunk.len());
        let read = io.read(&mut chunk[..want]).await?;
        if read == 0 {
            return Err(ProtocolError::HandshakeIncomplete.into());
        }
        let had = head.len();
        head.extend_from_slice(&chunk[..read]);
        // Parsing only once the head can have ended keeps a server that
        // sends it a byte at a time from making each read parse all that
        // came before: the square of the budget, some 2 GiB of work. Only
        // the new bytes, and the two before them that a terminator may
        // start in, can hold an end not seen before.
        if !ends_head(&head[had.saturating_sub(2)..]) {
            continue;
        }
        if let Some(parsed) = parse(&head)? {
            break parsed;
        }
    };
    let tail = head.split_off(used);
    Ok((response, tail))
}

/// Whether `bytes` hold the blank line that ends a response head. The
/// parser takes a bare line feed for a line's end as well as CR LF, so
/// either does here too.
fn ends_head(bytes: &[u8]) -> bool {
    bytes
        .iter()
        .enumerate()
        .any(|(i, &b)| b == b'\n' && matches!(&bytes[i + 1..], [b'\n', ..] | [b'\r', b'\n', ..]))
}

/// Checks the server's answer as RFC 6455 §4.1 asks: the subprotocol it
/// chose, empty for none.
fn verify(response: Response, accept: &str, asked: &[String]) -> tungstenite::Result<String> {
    if response.status() != StatusCode::SWITCHING_PROTOCOLS {
        return Err(tungstenite::Error::Http(Box::new(response)));
    }
    let headers = response.headers();
    let header = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    if !header("Upgrade").is_some_and(|v| v.eq_ignore_ascii_case("websocket")) {
        return Err(ProtocolError::MissingUpgradeWebSocketHeader.into());
    }
    let upgrade = |v: &str| {
        v.split(',')
            .any(|t| t.trim().eq_ignore_ascii_case("Upgrade"))
    };
    if !header("Connection").is_some_and(upgrade) {
        return Err(ProtocolError::MissingConnectionUpgradeHeader.into());
    }
    if header("Sec-WebSocket-Accept") != Some(accept) {
        return Err(ProtocolError::SecWebSocketAcceptKeyMismatch.into());
    }
    let Some(chosen) = headers.get("Sec-WebSocket-Protocol") else {
        return Ok(String::new());
    };
    let refused = |why| ProtocolError::SecWebSocketSubProtocolError(why).into();
    if asked.is_empty() {
        return Err(refused(
            SubProtocolError::ServerSentSubProtocolNoneRequested,
        ));
    }
    match chosen.to_str() {
        Ok(chosen) if asked.iter().any(|p| p == chosen) => Ok(chosen.to_owned()),
        _ => Err(refused(SubProtocolError::InvalidSubProtocol)),
    }
}

fn handshake_error(e: tungstenite::Error) -> String {
    match e {
        tungstenite::Error::Http(response) => {
            format!(
                "The server refused the WebSocket: HTTP {}",
                response.status()
            )
        }
        e => e.to_string(),
    }
}

/// TLS as a browser checks it: the webpki roots.
fn tls() -> tokio_rustls::TlsConnector {
    static CONFIG: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
    let config = CONFIG.get_or_init(|| {
        trusting(rustls::RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        })
    });
    tokio_rustls::TlsConnector::from(Arc::clone(config))
}

/// A client that trusts `roots`, on ring, the provider named here so that
/// whatever else links rustls with another changes nothing.
fn trusting(roots: rustls::RootCertStore) -> Arc<rustls::ClientConfig> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Arc::new(
        rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .expect("ring speaks TLS 1.2 and 1.3")
            .with_root_certificates(roots)
            .with_no_client_auth(),
    )
}

/// How many unanswered pings a connection remembers: a peer that never
/// answers would otherwise have every ping the application sends kept.
const PINGS_KEPT: usize = 64;

/// The pings a connection sent that have not been answered yet, each with
/// its payload and when it was sent, oldest first.
#[derive(Default)]
struct Pings(VecDeque<(Vec<u8>, Instant)>);

impl Pings {
    fn sent(&mut self, payload: Vec<u8>, at: Instant) {
        if self.0.len() == PINGS_KEPT {
            self.0.pop_front();
        }
        self.0.push_back((payload, at));
    }

    /// How long the ping a pong of `payload` answers took, in
    /// milliseconds: the oldest waiting one with that payload. A peer may
    /// answer only its most recent ping (RFC 6455 §5.5.3), so the ones
    /// sent before it are answered with it. A pong no ping waits for (a
    /// heartbeat, which §5.5.3 allows) took no time, and answers none.
    fn answered(&mut self, payload: &[u8], now: Instant) -> f64 {
        let Some(i) = self.0.iter().position(|(p, _)| p == payload) else {
            return 0.0;
        };
        self.0
            .drain(..=i)
            .next_back()
            .map_or(0.0, |(_, sent)| (now - sent).as_millis() as f64)
    }
}

/// How a connection's pump stopped.
enum Stop {
    /// It ended as told: a fault, or the peer gone.
    Ended(Event),
    /// The peer sent its close frame.
    PeerClosed,
    /// The application closed the socket, and all it sent was written.
    Closed,
}

type Sink = futures::stream::SplitSink<Ws, Message>;
/// A message being written: the sink is the write's while it lasts, and
/// comes back with how it went.
type Writing = Pin<Box<dyn Future<Output = (Sink, Result<(), tungstenite::Error>)> + Send>>;
type Telling<'a> = Pin<Box<dyn Future<Output = ()> + Send + 'a>>;

/// Carries messages both ways until one end closes; what ended it.
///
/// Each way has at most one message under way, the other way going on
/// meanwhile: a peer that takes a large send slowly, or never, still has
/// what it sends heard (messages, pongs, its close), and an application
/// slow to take what arrives still has its sends written. Messages one
/// way keep their order.
async fn pump(ws: Ws, queue: Queue, inbox: &UiHandle<Job>, deliver: &Deliver) -> Event {
    let Queue {
        mut rx,
        queued,
        mut stop,
    } = queue;
    let (sink, mut stream) = ws.split();
    let mut sink = Some(sink);
    let mut pings = Pings::default();
    // Set when the application closes the socket: by then what it sent
    // before has been written, its close frame and the server's answer
    // exchanged, or the connection is let go.
    let mut closing: Option<Instant> = None;
    // The message being written, and what it holds of the outbox.
    let mut writing: Option<(Writing, usize)> = None;
    // What arrived, being handed to the Engine thread.
    let mut telling: Option<Telling<'_>> = None;
    let stopped = loop {
        tokio::select! {
            out = rx.recv(), if writing.is_none() => {
                let Some(out) = out else { break Stop::Closed };
                let cost = out.cost();
                let message = match out {
                    Out::Text(t) => Message::text(t),
                    Out::Binary(b) => Message::binary(b),
                    Out::Ping(p) => {
                        pings.sent(p.clone(), Instant::now());
                        Message::Ping(p.into())
                    }
                };
                let mut owned = sink.take().expect("free while nothing is written");
                writing = Some((
                    Box::pin(async move {
                        let sent = owned.send(message).await;
                        (owned, sent)
                    }),
                    cost,
                ));
            }
            (back, sent) = async { writing.as_mut().expect("guarded").0.as_mut().await }, if writing.is_some() => {
                let (_, cost) = writing.take().expect("polled");
                sink = Some(back);
                match sent {
                    Ok(()) => {
                        queued.fetch_sub(cost, Ordering::AcqRel);
                    }
                    Err(e) => break Stop::Ended(ended(e)),
                }
            }
            _ = &mut stop, if closing.is_none() => {
                closing = Some(Instant::now() + CLOSE_WAIT);
            }
            // A peer that stops reading holds a write until its buffers
            // drain, perhaps never: once the application has closed the
            // socket, the connection is let go when its closing time ends.
            () = tokio::time::sleep_until(closing.unwrap_or_else(Instant::now)), if closing.is_some() => {
                break Stop::Ended(Event::Closed);
            }
            () = async { telling.as_mut().expect("guarded").as_mut().await }, if telling.is_some() => {
                telling = None;
            }
            // What arrives is read only once what came before it has been
            // handed on: one that talks faster than the application takes
            // waits, and feels it as TCP back-pressure.
            got = stream.next(), if telling.is_none() => match got {
                Some(Ok(Message::Text(t))) => {
                    telling = Some(Box::pin(tell(inbox, deliver, Event::Text(t.as_str().to_owned()))));
                }
                Some(Ok(Message::Binary(b))) => {
                    telling = Some(Box::pin(tell(inbox, deliver, Event::Binary(b.to_vec()))));
                }
                Some(Ok(Message::Pong(p))) => {
                    let took = pings.answered(&p, Instant::now());
                    telling = Some(Box::pin(tell(inbox, deliver, Event::Pong(took, p.to_vec()))));
                }
                Some(Ok(Message::Close(_))) => break Stop::PeerClosed,
                None => break Stop::Ended(Event::Closed),
                Some(Ok(_)) => {}
                Some(Err(e)) => break Stop::Ended(ended(e)),
            }
        }
    };
    // What arrived before the end is told before it.
    if let Some(telling) = telling {
        telling.await;
    }
    match stopped {
        Stop::Ended(event) => event,
        // tungstenite answers pings and the server's close itself, but
        // only queues the answer to a close: it is flushed before the
        // connection is dropped, or the server never hears it.
        Stop::PeerClosed => {
            let _ = tokio::time::timeout(CLOSE_WAIT, async {
                // A write under way has the sink: the answer goes after it.
                let mut sink = match (sink, writing) {
                    (Some(sink), _) => sink,
                    (None, Some((write, _))) => write.await.0,
                    (None, None) => return,
                };
                let _ = sink.flush().await;
            })
            .await;
            Event::Closed
        }
        // The application closed it: a close frame, then the server's
        // answer, for as long as a server may reasonably take.
        Stop::Closed => {
            let by = closing.unwrap_or_else(|| Instant::now() + CLOSE_WAIT);
            // Nothing is under way: the outbox ended between writes.
            drop(writing);
            let _ = tokio::time::timeout_at(by, async {
                if let Some(mut sink) = sink {
                    let _ = sink.send(Message::Close(None)).await;
                }
                while let Some(Ok(_)) = stream.next().await {}
            })
            .await;
            Event::Closed
        }
    }
}

fn ended(e: tungstenite::Error) -> Event {
    match e {
        tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed => Event::Closed,
        e => Event::Failed(e.to_string()),
    }
}

// wss:// needs a server whose certificate a root vouches for, which the
// scenarios' loopback server (ws:// only) has not: these serve TLS on
// loopback with a certificate made for the test.
#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use futures::{SinkExt, StreamExt};
    use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
    use tokio::net::TcpListener;
    use tokio_tungstenite::tungstenite::Message;

    use std::sync::atomic::Ordering;
    use std::time::Duration;

    use ljos_engine::Engine;
    use ljos_platform::Job;
    use ljos_runtime::{UiHandle, UiInbox};

    use tokio::time::Instant;

    use super::{
        CLOSE_WAIT, Deliver, Event, HANDSHAKE_BUDGET, OUTBOX_BUDGET, Out, Pings, Refused,
        handshake, open, outbox, pump, read_head, tls, trusting,
    };

    /// A certificate authority, and a certificate it signed for `localhost`.
    fn certificates() -> (
        CertificateDer<'static>,
        CertificateDer<'static>,
        PrivateKeyDer<'static>,
    ) {
        let mut params = rcgen::CertificateParams::new(Vec::<String>::new()).unwrap();
        params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        let ca_key = rcgen::KeyPair::generate().unwrap();
        let ca = params.self_signed(&ca_key).unwrap();
        let issuer = rcgen::Issuer::new(params, ca_key);
        let key = rcgen::KeyPair::generate().unwrap();
        let leaf = rcgen::CertificateParams::new(vec!["localhost".to_owned()])
            .unwrap()
            .signed_by(&key, &issuer)
            .unwrap();
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
        (ca.der().clone(), leaf.der().clone(), key)
    }

    /// Serves wss:// on loopback with `leaf`: each connection is sent
    /// "hello". Its port.
    async fn serve(leaf: CertificateDer<'static>, key: PrivateKeyDer<'static>) -> u16 {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![leaf], key)
            .unwrap();
        let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((tcp, _)) = listener.accept().await {
                let acceptor = acceptor.clone();
                tokio::spawn(async move {
                    let Ok(tls) = acceptor.accept(tcp).await else {
                        return;
                    };
                    if let Ok(mut ws) = tokio_tungstenite::accept_async(tls).await {
                        let _ = ws.send(Message::text("hello")).await;
                        while let Some(Ok(_)) = ws.next().await {}
                    }
                });
            }
        });
        port
    }

    #[tokio::test]
    async fn a_server_whose_certificate_a_root_vouches_for_opens() {
        let (ca, leaf, key) = certificates();
        let port = serve(leaf, key).await;
        let mut roots = rustls::RootCertStore::empty();
        roots.add(ca).unwrap();
        let tls = tokio_rustls::TlsConnector::from(trusting(roots));
        let (mut ws, _) = open(&format!("wss://localhost:{port}/"), &[], &tls)
            .await
            .unwrap();
        let got = ws.next().await.unwrap().unwrap();
        assert_eq!(got, Message::text("hello"));
    }

    #[tokio::test]
    async fn a_certificate_for_another_name_is_refused() {
        let (ca, leaf, key) = certificates();
        let port = serve(leaf, key).await;
        let mut roots = rustls::RootCertStore::empty();
        roots.add(ca).unwrap();
        let tls = tokio_rustls::TlsConnector::from(trusting(roots));
        let why = open(&format!("wss://127.0.0.1:{port}/"), &[], &tls)
            .await
            .err()
            .unwrap();
        assert!(why.contains("not valid for name"), "{why}");
    }

    #[test]
    fn a_peer_that_takes_nothing_has_sends_refused_past_the_budget() {
        let (out, queue) = outbox();
        // One message of any size goes when nothing waits.
        assert_eq!(out.send(Out::Binary(vec![0; OUTBOX_BUDGET + 1])), Ok(()));
        assert_eq!(out.send(Out::Text("more".into())), Err(Refused::Full));
        // What the connection took and wrote makes room again.
        queue.queued.fetch_sub(OUTBOX_BUDGET + 1, Ordering::AcqRel);
        assert_eq!(out.send(Out::Text("more".into())), Ok(()));
        drop(queue);
        assert_eq!(out.send(Out::Text("gone".into())), Err(Refused::Gone));
    }

    #[test]
    fn empty_messages_a_peer_never_takes_are_refused_past_the_budget() {
        let (out, _queue) = outbox();
        assert_eq!(out.send(Out::Text("first".into())), Ok(()));
        // Each empty message still takes room in the queue: there is a
        // number of them past which the next is refused.
        let refused = (0..=OUTBOX_BUDGET)
            .map(|_| out.send(Out::Text(String::new())))
            .position(|sent| sent == Err(Refused::Full));
        assert!(
            refused.is_some(),
            "empty messages should not queue without end"
        );
    }

    #[test]
    fn a_pong_answers_the_ping_whose_payload_it_carries() {
        let t0 = Instant::now();
        let mut pings = Pings::default();
        pings.sent(b"a".to_vec(), t0);
        // A heartbeat while "a" waits is no answer to it: it took no time.
        assert_eq!(pings.answered(b"beat", t0 + Duration::from_millis(30)), 0.0);
        assert_eq!(pings.answered(b"a", t0 + Duration::from_millis(50)), 50.0);
        // Answered, "a" is no longer waiting: the same payload again is
        // unsolicited.
        assert_eq!(pings.answered(b"a", t0 + Duration::from_millis(70)), 0.0);
    }

    #[test]
    fn a_pong_for_the_latest_ping_answers_those_before_it_too() {
        // RFC 6455 §5.5.3: a peer may answer only the most recent ping.
        let t0 = Instant::now();
        let mut pings = Pings::default();
        pings.sent(b"a".to_vec(), t0);
        pings.sent(b"b".to_vec(), t0 + Duration::from_millis(10));
        assert_eq!(pings.answered(b"b", t0 + Duration::from_millis(40)), 30.0);
        assert_eq!(pings.answered(b"a", t0 + Duration::from_millis(60)), 0.0);
    }

    #[test]
    fn pings_with_the_same_payload_are_answered_in_order() {
        let t0 = Instant::now();
        let mut pings = Pings::default();
        pings.sent(Vec::new(), t0);
        pings.sent(Vec::new(), t0 + Duration::from_millis(10));
        assert_eq!(pings.answered(b"", t0 + Duration::from_millis(20)), 20.0);
        assert_eq!(pings.answered(b"", t0 + Duration::from_millis(25)), 15.0);
    }

    /// Serves ws:// on loopback; each connection is given to `serve`.
    async fn serve_plain<F, Fut>(serve: F) -> u16
    where
        F: Fn(tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>) -> Fut
            + Send
            + Sync
            + 'static,
        Fut: std::future::Future<Output = ()> + Send + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let serve = Arc::new(serve);
        tokio::spawn(async move {
            while let Ok((tcp, _)) = listener.accept().await {
                let serve = Arc::clone(&serve);
                tokio::spawn(async move {
                    if let Ok(ws) = tokio_tungstenite::accept_async(tcp).await {
                        serve(ws).await;
                    }
                });
            }
        });
        port
    }

    /// Serves ws:// on loopback, answering each handshake by hand: with
    /// `protocol` as the subprotocol chosen (none for `None`), then the
    /// text "hello" in the same write. Its port.
    async fn serve_by_hand(protocol: Option<&'static str>) -> u16 {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((tcp, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let mut tcp = BufReader::new(tcp);
                    let mut key = String::new();
                    loop {
                        let mut line = String::new();
                        if tcp.read_line(&mut line).await.unwrap_or(0) == 0 {
                            return;
                        }
                        let line = line.trim_end();
                        if line.is_empty() {
                            break;
                        }
                        if let Some((name, value)) = line.split_once(':')
                            && name.eq_ignore_ascii_case("sec-websocket-key")
                        {
                            key = value.trim().to_owned();
                        }
                    }
                    let accept = tokio_tungstenite::tungstenite::handshake::derive_accept_key(
                        key.as_bytes(),
                    );
                    let protocol = protocol
                        .map(|p| format!("Sec-WebSocket-Protocol: {p}\r\n"))
                        .unwrap_or_default();
                    let mut answer = format!(
                        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n{protocol}\r\n"
                    )
                    .into_bytes();
                    // An unmasked text frame, "hello", right behind the response.
                    answer.extend_from_slice(&[0x81, 5]);
                    answer.extend_from_slice(b"hello");
                    let _ = tcp.get_mut().write_all(&answer).await;
                    let mut rest = Vec::new();
                    let _ = tokio::io::AsyncReadExt::read_to_end(&mut tcp, &mut rest).await;
                });
            }
        });
        port
    }

    #[tokio::test]
    async fn a_server_that_chooses_none_of_the_subprotocols_asked_for_opens_with_none() {
        let port = serve_by_hand(None).await;
        let asked = ["v2.echo".to_owned(), "v1.echo".to_owned()];
        let (mut ws, chosen) = open(&format!("ws://127.0.0.1:{port}/"), &asked, &tls())
            .await
            .unwrap();
        assert_eq!(chosen, "");
        // What the server sent behind its response is the first message.
        assert_eq!(ws.next().await.unwrap().unwrap(), Message::text("hello"));
    }

    #[tokio::test]
    async fn a_server_that_chooses_one_of_the_subprotocols_asked_for_opens_with_it() {
        let port = serve_by_hand(Some("v1.echo")).await;
        let asked = ["v2.echo".to_owned(), "v1.echo".to_owned()];
        let (_, chosen) = open(&format!("ws://127.0.0.1:{port}/"), &asked, &tls())
            .await
            .unwrap();
        assert_eq!(chosen, "v1.echo");
    }

    #[tokio::test]
    async fn a_server_that_chooses_a_subprotocol_not_asked_for_is_refused() {
        let port = serve_by_hand(Some("v3.echo")).await;
        let asked = ["v2.echo".to_owned()];
        let why = open(&format!("ws://127.0.0.1:{port}/"), &asked, &tls())
            .await
            .err()
            .unwrap();
        assert!(why.contains("SubProtocol"), "{why}");
        let why = open(&format!("ws://127.0.0.1:{port}/"), &[], &tls())
            .await
            .err()
            .unwrap();
        assert!(why.contains("SubProtocol"), "{why}");
    }

    /// A server that starts its response and never ends its headers, and
    /// hands over as much of them as each read asks for. How many bytes
    /// it has handed over.
    struct EndlessHeaders(Arc<std::sync::atomic::AtomicUsize>);

    impl tokio::io::AsyncRead for EndlessHeaders {
        fn poll_read(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
            buf: &mut tokio::io::ReadBuf<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            const START: &[u8] = b"HTTP/1.1 101 Switching Protocols\r\nX: ";
            let given = self.0.load(Ordering::Relaxed);
            let bytes: Vec<u8> = (given..given + buf.remaining())
                .map(|i| START.get(i).copied().unwrap_or(b'x'))
                .collect();
            buf.put_slice(&bytes);
            self.0.fetch_add(bytes.len(), Ordering::Relaxed);
            std::task::Poll::Ready(Ok(()))
        }
    }

    impl tokio::io::AsyncWrite for EndlessHeaders {
        fn poll_write(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
            buf: &[u8],
        ) -> std::task::Poll<std::io::Result<usize>> {
            std::task::Poll::Ready(Ok(buf.len()))
        }

        fn poll_flush(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Ready(Ok(()))
        }

        fn poll_shutdown(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Ready(Ok(()))
        }
    }

    #[tokio::test]
    async fn a_response_whose_headers_never_end_is_read_no_further_than_the_budget() {
        use tokio_tungstenite::tungstenite::client::IntoClientRequest;
        let given = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let request = "ws://127.0.0.1/".into_client_request().unwrap();
        let ended = handshake(request, Box::new(EndlessHeaders(Arc::clone(&given)))).await;
        assert!(
            matches!(
                ended,
                Err(tokio_tungstenite::tungstenite::Error::AttackAttempt)
            ),
            "the handshake should be given up on"
        );
        assert_eq!(given.load(Ordering::Relaxed), HANDSHAKE_BUDGET);
    }

    /// A server that hands over `bytes` one per read, then nothing more.
    struct Drip(Vec<u8>, usize);

    impl tokio::io::AsyncRead for Drip {
        fn poll_read(
            mut self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
            buf: &mut tokio::io::ReadBuf<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            let at = self.1;
            if let Some(&byte) = self.0.get(at) {
                buf.put_slice(&[byte]);
                self.1 += 1;
            }
            std::task::Poll::Ready(Ok(()))
        }
    }

    impl tokio::io::AsyncWrite for Drip {
        fn poll_write(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
            buf: &[u8],
        ) -> std::task::Poll<std::io::Result<usize>> {
            std::task::Poll::Ready(Ok(buf.len()))
        }

        fn poll_flush(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Ready(Ok(()))
        }

        fn poll_shutdown(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Ready(Ok(()))
        }
    }

    /// Parsing the whole head again after every read costs the square of
    /// its length when a server sends it a byte at a time: about 2 GiB of
    /// parsing at the budget.
    #[tokio::test]
    async fn a_response_sent_a_byte_at_a_time_is_parsed_once_its_head_has_ended() {
        use tokio_tungstenite::tungstenite::handshake::client::Response;
        use tokio_tungstenite::tungstenite::handshake::machine::TryParse;
        let head = b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nX-Padding: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\r\n\r\n";
        let mut sent = head.to_vec();
        sent.extend_from_slice(&[0x81, 5]);
        sent.extend_from_slice(b"hello");
        // The frame arrives in the same reads as the head when the server
        // sends both at once; a byte at a time, the head ends first.
        let mut io: Box<dyn super::Io> = Box::new(Drip(sent, 0));
        let mut parses = 0;
        let (response, tail) = read_head(&mut io, |bytes| {
            parses += 1;
            Response::try_parse(bytes)
        })
        .await
        .unwrap();
        assert_eq!(response.status(), 101);
        assert_eq!(parses, 1, "the head was parsed before it had ended");
        assert!(tail.is_empty(), "nothing past the head was read");
        let mut rest = Vec::new();
        tokio::io::AsyncReadExt::read_to_end(&mut io, &mut rest)
            .await
            .unwrap();
        assert_eq!(rest, [&[0x81, 5][..], b"hello"].concat());
    }

    /// A head that ends with bare line feeds, which the parser accepts too.
    #[tokio::test]
    async fn a_response_whose_lines_end_in_bare_line_feeds_is_parsed() {
        use tokio_tungstenite::tungstenite::handshake::client::Response;
        use tokio_tungstenite::tungstenite::handshake::machine::TryParse;
        let mut io: Box<dyn super::Io> = Box::new(Drip(
            b"HTTP/1.1 101 Switching Protocols\nUpgrade: websocket\n\nrest".to_vec(),
            0,
        ));
        let (response, _) = read_head(&mut io, Response::try_parse).await.unwrap();
        assert_eq!(response.status(), 101);
    }

    fn quiet() -> (UiInbox<Job>, UiHandle<Job>, Deliver) {
        let (inbox, handle) = UiInbox::channel(8);
        (inbox, handle, Arc::new(|_: &Engine, _| {}))
    }

    #[tokio::test]
    async fn closed_while_a_write_the_peer_never_takes_is_under_way_it_ends() {
        // The server never reads: the write fills the socket's buffers and
        // waits for room that never comes.
        let port = serve_plain(|ws| async move {
            let _held = ws;
            std::future::pending::<()>().await;
        })
        .await;
        let (ws, _) = open(&format!("ws://127.0.0.1:{port}/"), &[], &tls())
            .await
            .unwrap();
        let (out, queue) = outbox();
        let (_inbox, handle, deliver) = quiet();
        let pump = tokio::spawn(async move { pump(ws, queue, &handle, &deliver).await });
        out.send(Out::Binary(vec![0; 64 << 20])).unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(
            !pump.is_finished(),
            "the write should be waiting on the peer"
        );
        drop(out);
        let ended = tokio::time::timeout(CLOSE_WAIT * 3, pump).await;
        assert!(
            matches!(ended, Ok(Ok(Event::Closed))),
            "the connection should end within its closing time"
        );
    }

    #[tokio::test]
    async fn what_the_peer_sends_is_heard_while_a_write_it_never_takes_is_under_way() {
        // The server never reads, but speaks once the write has filled the
        // socket's buffers.
        let port = serve_plain(|mut ws| async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            let _ = ws.send(Message::text("hello")).await;
            std::future::pending::<()>().await;
        })
        .await;
        let (ws, _) = open(&format!("ws://127.0.0.1:{port}/"), &[], &tls())
            .await
            .unwrap();
        let (out, queue) = outbox();
        let (inbox, handle, deliver) = quiet();
        let pump = tokio::spawn(async move { pump(ws, queue, &handle, &deliver).await });
        out.send(Out::Binary(vec![0; 64 << 20])).unwrap();
        let heard = tokio::time::timeout(Duration::from_secs(3), async {
            while inbox.is_empty() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await;
        assert!(
            !pump.is_finished(),
            "the write should still be waiting on the peer"
        );
        assert!(
            heard.is_ok(),
            "the peer's message should reach the inbox while the write waits"
        );
        drop(out);
        let ended = tokio::time::timeout(CLOSE_WAIT * 3, pump).await;
        assert!(
            matches!(ended, Ok(Ok(Event::Closed))),
            "the connection should end within its closing time"
        );
    }

    #[tokio::test]
    async fn closed_by_the_server_it_answers_the_close() {
        let (heard_tx, heard) = tokio::sync::oneshot::channel();
        let heard_tx = std::sync::Mutex::new(Some(heard_tx));
        let port = serve_plain(move |mut ws| {
            let heard_tx = heard_tx.lock().unwrap().take();
            async move {
                ws.send(Message::Close(None)).await.unwrap();
                let answer = tokio::time::timeout(CLOSE_WAIT, ws.next()).await;
                let answered = matches!(answer, Ok(Some(Ok(Message::Close(_)))));
                if let Some(tx) = heard_tx {
                    let _ = tx.send(answered);
                }
            }
        })
        .await;
        let (ws, _) = open(&format!("ws://127.0.0.1:{port}/"), &[], &tls())
            .await
            .unwrap();
        let (_out, queue) = outbox();
        let (_inbox, handle, deliver) = quiet();
        let ended = pump(ws, queue, &handle, &deliver).await;
        assert!(matches!(ended, Event::Closed));
        assert!(
            heard.await.unwrap(),
            "the server should hear the answer to its close"
        );
    }

    #[tokio::test]
    async fn a_certificate_no_public_root_vouches_for_is_refused() {
        let (_, leaf, key) = certificates();
        let port = serve(leaf, key).await;
        let why = open(&format!("wss://localhost:{port}/"), &[], &tls())
            .await
            .err()
            .unwrap();
        assert!(why.contains("UnknownIssuer"), "{why}");
    }
}
