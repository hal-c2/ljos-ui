//! Streamable HTTP for a surface, on this machine only (ARCHITECTURE.md
//! §19.7).
//!
//! The server has its own thread with a single-threaded tokio runtime, so
//! an application needs no runtime of its own to be inspected. That thread
//! sleeps in the kernel until a client writes: there is no keep-alive ping
//! and no session to expire, and only a request that is still coming in is
//! timed, so a connected client that asks nothing costs no CPU. Each `POST`
//! is answered on its own (MCP's stateless mode), which is also what lets a
//! client reconnect after the application was restarted without a handshake
//! to repeat.
//!
//! A client that was answered may keep its connection for as long as it
//! likes. The first byte of its next request is what starts that request's
//! time. When every connection the server may have is taken, the one that
//! has been at rest the longest is closed for the client that comes.
//!
//! The server listens on this machine: the loopback address or a Unix
//! socket only its owner can open. Any other address needs two words, an
//! address given on purpose and [`HttpConfig::insecure_lan`], and comes
//! with a loud warning ([`LAN_WARNING`]); the token still has to be shown.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::future::poll_fn;
use std::io::IoSlice;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, ready};
use std::time::{Duration, Instant};

use bytes::Bytes;
use http::{Request, Response, StatusCode, header};
use http_body_util::{BodyExt as _, Full, Limited, combinators::BoxBody};
use hyper::body::{Body as _, Frame, Incoming, SizeHint};
use hyper_util::rt::TokioIo;
use rmcp::ServerHandler;
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::never::NeverSessionManager,
};
use tokio::io::{AsyncBufRead as _, AsyncRead, AsyncWrite, BufReader, ReadBuf};
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore, oneshot};
use tokio::time::{Sleep, sleep_until, timeout_at};

use super::RmcpServer;
use crate::ConnectionId;
use crate::{CapSet, McpSurface, RateLimit, Token, TokenFile, TokenFileError};

/// The path the server answers on.
pub const MCP_PATH: &str = "/mcp";

// Absolute read deadlines stop trickling clients from retaining connection permits.
// Only request input is timed: app_watch may legitimately wait for an hour,
// and a client that was answered may stay connected and ask nothing.
const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(5);
const BODY_READ_TIMEOUT: Duration = Duration::from_secs(5);
// Inspector requests carry commands, not assets. Bound allocation even for chunked input.
const MAX_REQUEST_BODY: usize = 1024 * 1024;

/// What is printed, loudly, when the server listens beyond this machine.
pub const LAN_WARNING: &str = "the inspector listens on an address that is not this machine's: \
     anyone on the network who gets the token can read this application and, with the \
     capabilities granted, drive it. Use it on a network you trust, for as long as you need it";

/// Where the server listens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Listen {
    /// `127.0.0.1` and this port; `0` lets the system choose one.
    Loopback(u16),
    /// An address given on purpose (`--mcp-bind`). One that is not this
    /// machine's is refused unless [`HttpConfig::insecure_lan`] is set.
    Address(SocketAddr),
    /// A Unix socket only its owner can connect to.
    #[cfg(unix)]
    Unix(PathBuf),
}

#[derive(Clone, Debug)]
pub struct HttpConfig {
    pub listen: Listen,
    /// What every client of this server may do.
    pub caps: CapSet,
    /// Where the address and the token are written for clients to read.
    pub token_file: Option<PathBuf>,
    /// The calls a second a client with the token is answered (§19.7):
    /// [`DEFAULT_CALLS_PER_SECOND`](crate::DEFAULT_CALLS_PER_SECOND) unless
    /// whoever started the application grants more, within
    /// [`CALLS_PER_SECOND`](crate::CALLS_PER_SECOND). Written to the token
    /// file.
    pub calls_per_second: u32,
    /// More connections than this are closed as they come, unless one
    /// whose client was answered and asks nothing can be closed instead.
    pub max_connections: usize,
    /// The second word that an address beyond this machine needs
    /// (`--mcp-insecure-lan`).
    pub insecure_lan: bool,
    /// Remove the token file and the socket, and end the process as the
    /// signal would have, when it gets SIGINT or SIGTERM. A process that is
    /// killed by a signal runs no destructor, so without this its token
    /// file would stay and name an address where nothing listens. For the
    /// process of an application, not for a test that hosts a server.
    pub clean_up_on_signals: bool,
}

impl HttpConfig {
    pub fn loopback(caps: CapSet) -> Self {
        HttpConfig {
            listen: Listen::Loopback(0),
            caps,
            token_file: None,
            calls_per_second: crate::DEFAULT_CALLS_PER_SECOND,
            max_connections: 32,
            insecure_lan: false,
            clean_up_on_signals: false,
        }
    }

    #[must_use]
    pub fn token_file(mut self, path: impl Into<PathBuf>) -> Self {
        self.token_file = Some(path.into());
        self
    }
}

#[derive(Debug, thiserror::Error)]
pub enum HttpError {
    #[error("cannot listen on {what}: {source}")]
    Bind {
        what: String,
        source: std::io::Error,
    },
    #[error(
        "cannot listen on {addr}: it is not an address of this machine. Start the application \
         with `--mcp-bind {addr}` and `--mcp-insecure-lan` to listen there anyway"
    )]
    NotLoopback { addr: SocketAddr },
    #[error(transparent)]
    SocketPath(#[from] crate::SocketPathError),
    #[error(transparent)]
    Token(#[from] TokenFileError),
    #[error(transparent)]
    Rate(#[from] crate::RateError),
    #[error("cannot start the MCP server thread: {0}")]
    Thread(std::io::Error),
    #[error("the MCP server stopped by panicking: {0}")]
    Panicked(String),
}

/// Whether the server may listen on `addr`: any address of this machine,
/// and one beyond it only with `insecure_lan`. Returns the warning that
/// must be shown when it is one beyond.
///
/// # Errors
/// `addr` is not this machine's and `insecure_lan` is not set.
pub fn bind_policy(
    addr: SocketAddr,
    insecure_lan: bool,
) -> Result<Option<&'static str>, HttpError> {
    if addr.ip().is_loopback() {
        Ok(None)
    } else if insecure_lan {
        Ok(Some(LAN_WARNING))
    } else {
        Err(HttpError::NotLoopback { addr })
    }
}

/// A running server. It stops, and its token file and socket are removed,
/// when this is dropped.
pub struct HttpServer {
    url: String,
    addr: Option<SocketAddr>,
    token: Token,
    token_file: Option<TokenFile>,
    socket: Option<PathBuf>,
    warning: Option<&'static str>,
    shutdown: Arc<Notify>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl std::fmt::Debug for HttpServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpServer")
            .field("url", &self.url)
            .field("token_file", &self.token_file)
            .finish_non_exhaustive()
    }
}

enum Listener {
    Tcp(tokio::net::TcpListener),
    #[cfg(unix)]
    Unix(tokio::net::UnixListener),
}

enum StdListener {
    Tcp(std::net::TcpListener),
    #[cfg(unix)]
    Unix(std::os::unix::net::UnixListener),
}

impl StdListener {
    /// Must be called inside the runtime that will serve it. Done before
    /// the server's thread starts, so a listener the runtime cannot take
    /// is an error of `start`, not a server that quietly never listens.
    fn into_tokio(self) -> std::io::Result<Listener> {
        Ok(match self {
            StdListener::Tcp(l) => Listener::Tcp(tokio::net::TcpListener::from_std(l)?),
            #[cfg(unix)]
            StdListener::Unix(l) => Listener::Unix(tokio::net::UnixListener::from_std(l)?),
        })
    }
}

type Body = BoxBody<Bytes, Infallible>;

tokio::task_local! {
    /// The accepted connection a request came in on. There are no sessions
    /// here (see the top of this file), so a client that stays connected
    /// keeps its id, and one that connects anew gets another.
    static CONNECTION: ConnectionId;
}

struct State<H> {
    token: Token,
    port: Option<u16>,
    /// Bound beyond this machine: `Host` may be any address.
    lan: bool,
    rate: Mutex<RateLimit>,
    service: StreamableHttpService<H, NeverSessionManager>,
}

/// Each `POST` answered by the handler that `handler` makes for it.
fn stateless<H: ServerHandler + Send + 'static>(
    handler: impl Fn() -> H + Send + Sync + 'static,
) -> StreamableHttpService<H, NeverSessionManager> {
    StreamableHttpService::new(
        move || Ok(handler()),
        Arc::new(NeverSessionManager::default()),
        StreamableHttpServerConfig::default()
            // Each of these would be a timer.
            .with_sse_keep_alive(None)
            .with_sse_retry(None)
            .with_legacy_session_mode(false)
            .with_json_response(true),
    )
}

impl HttpServer {
    /// Starts listening. The socket is bound before this returns, so the
    /// address in the token file is one a client can connect to at once.
    pub fn start<S: McpSurface>(surface: Arc<S>, config: HttpConfig) -> Result<Self, HttpError> {
        // Before anything listens: a rate outside the range is the
        // launcher's mistake, not a bound to be quietly moved.
        crate::check_calls_per_second(config.calls_per_second)?;
        let token = Token::generate()?;
        let wanted = match &config.listen {
            Listen::Loopback(port) => Some(SocketAddr::from((Ipv4Addr::LOCALHOST, *port))),
            Listen::Address(addr) => Some(*addr),
            #[cfg(unix)]
            Listen::Unix(_) => None,
        };
        let mut warning = None;
        if let Some(addr) = wanted {
            warning = bind_policy(addr, config.insecure_lan)?;
        }
        let lan = warning.is_some();
        let (listener, url, addr, socket) = match &config.listen {
            Listen::Loopback(_) | Listen::Address(_) => {
                let wanted = wanted.unwrap_or_else(|| SocketAddr::from((Ipv4Addr::LOCALHOST, 0)));
                let bind = |source| HttpError::Bind {
                    what: wanted.to_string(),
                    source,
                };
                let l = std::net::TcpListener::bind(wanted).map_err(bind)?;
                l.set_nonblocking(true).map_err(bind)?;
                let addr = l.local_addr().map_err(bind)?;
                let url = format!("http://{addr}{MCP_PATH}");
                (StdListener::Tcp(l), url, Some(addr), None)
            }
            #[cfg(unix)]
            Listen::Unix(path) => {
                use std::os::unix::fs::PermissionsExt as _;
                // Before anything is removed or made, and never answered by
                // choosing another place.
                crate::check_socket_path(path)?;
                let bind = |source| HttpError::Bind {
                    what: path.display().to_string(),
                    source,
                };
                // A socket file left by a process that died is in the way
                // of `bind`; anything else there is not ours to remove.
                if std::fs::symlink_metadata(path).is_ok_and(|m| {
                    use std::os::unix::fs::FileTypeExt as _;
                    m.file_type().is_socket()
                }) {
                    std::fs::remove_file(path).map_err(bind)?;
                }
                let l = std::os::unix::net::UnixListener::bind(path).map_err(bind)?;
                std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
                    .map_err(bind)?;
                l.set_nonblocking(true).map_err(bind)?;
                let url = format!("unix:{}", path.display());
                (StdListener::Unix(l), url, None, Some(path.clone()))
            }
        };
        let runtime = Unstarted(Some(
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(HttpError::Thread)?,
        ));
        let listener = {
            let _in_runtime = runtime.get().enter();
            listener.into_tokio().map_err(|source| {
                // Bound a moment ago by this call, so no one else's.
                if let Some(path) = &socket {
                    let _ = std::fs::remove_file(path);
                }
                HttpError::Bind {
                    what: url.clone(),
                    source,
                }
            })?
        };
        // The handlers are in place before the token file names this
        // process, so a signal that comes the moment a client reads the
        // file is already cleaned up after.
        let ends = if config.clean_up_on_signals {
            let _in_runtime = runtime.get().enter();
            Ends::install()
        } else {
            None
        };
        let token_file = match &config.token_file {
            Some(path) => Some(TokenFile::write(
                path,
                &url,
                &token,
                config.caps,
                config.calls_per_second,
            )?),
            None => None,
        };
        let leftovers: Vec<PathBuf> = config
            .token_file
            .iter()
            .cloned()
            .chain(socket.clone())
            .collect();
        let shutdown = Arc::new(Notify::new());
        let thread = {
            let (token, shutdown) = (token.clone(), shutdown.clone());
            let port = addr.map(|a| a.port());
            std::thread::Builder::new()
                .name("ljos-mcp".into())
                .spawn(move || {
                    runtime.take().block_on(async move {
                        let caps = config.caps;
                        // Asked for each `POST`, which is answered on its
                        // own: the connection is what outlasts one.
                        let service = stateless(move || {
                            let connection = CONNECTION
                                .try_with(|c| *c)
                                .unwrap_or_else(|_| ConnectionId::next());
                            RmcpServer::on_connection(surface.clone(), caps, connection)
                        });
                        let state = Arc::new(State {
                            token,
                            port,
                            lan,
                            rate: Mutex::new(RateLimit::per_second(
                                usize::try_from(config.calls_per_second).unwrap_or(usize::MAX),
                            )),
                            service,
                        });
                        let serving = accept(listener, state, config.max_connections, shutdown);
                        match ends {
                            Some(mut ends) => tokio::select! {
                                () = serving => {}
                                code = ends.wait() => {
                                    for path in leftovers {
                                        let _ = std::fs::remove_file(path);
                                    }
                                    // As a shell reports a process that
                                    // a signal ended.
                                    end(code);
                                }
                            },
                            None => serving.await,
                        }
                    });
                })
                .map_err(HttpError::Thread)?
        };
        Ok(HttpServer {
            url,
            addr,
            token,
            token_file,
            socket,
            warning,
            shutdown,
            thread: Some(thread),
        })
    }

    /// `http://127.0.0.1:PORT/mcp`, or `unix:PATH`.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The loopback address; `None` for a Unix socket.
    pub fn addr(&self) -> Option<SocketAddr> {
        self.addr
    }

    pub fn token(&self) -> &Token {
        &self.token
    }

    /// What must be shown to whoever started the server, when it listens
    /// beyond this machine.
    pub fn warning(&self) -> Option<&'static str> {
        self.warning
    }

    pub fn token_file(&self) -> Option<&Path> {
        self.token_file.as_ref().map(TokenFile::path)
    }

    /// Stops listening, closes every connection and removes the token
    /// file. Returns when the server's thread has ended.
    ///
    /// # Errors
    /// The server's thread panicked; it is stopped and cleaned up after
    /// all the same.
    pub fn stop(&mut self) -> Result<(), HttpError> {
        // `notify_one` keeps the wake for a thread that is not waiting yet.
        self.shutdown.notify_one();
        let ended = match self.thread.take() {
            Some(thread) => thread.join(),
            None => Ok(()),
        };
        self.token_file = None;
        if let Some(path) = self.socket.take() {
            let _ = std::fs::remove_file(path);
        }
        ended.map_err(|panic| HttpError::Panicked(panic_message(panic.as_ref())))
    }
}

/// The server's runtime until its thread has it. `start` may be called
/// inside an application's own runtime, where dropping a runtime the usual
/// way blocks and so panics; one that `start` gives up on, or that a thread
/// that could not be made never ran, is let go without waiting.
struct Unstarted(Option<tokio::runtime::Runtime>);

impl Unstarted {
    fn get(&self) -> &tokio::runtime::Runtime {
        self.0.as_ref().expect("taken only by the server's thread")
    }

    fn take(mut self) -> tokio::runtime::Runtime {
        self.0.take().expect("taken only once")
    }
}

impl Drop for Unstarted {
    fn drop(&mut self) {
        if let Some(runtime) = self.0.take() {
            runtime.shutdown_background();
        }
    }
}

fn panic_message(panic: &(dyn std::any::Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic that carried no message".to_owned())
}

impl Drop for HttpServer {
    fn drop(&mut self) {
        // The panic was already printed by the hook; a drop has no one
        // to hand it to, and `stop` is there for whoever wants it.
        let _ = self.stop();
    }
}

/// Who gets the place of a connection that is told to go.
type Heir = oneshot::Sender<OwnedSemaphorePermit>;

/// The connections whose clients have their answers and have asked nothing
/// since, the one longest at rest first, each with what tells it to go. A
/// connection can be told only while it is listed, and one that is told is
/// off the list with that.
#[derive(Default)]
struct AtRest(Mutex<VecDeque<(ConnectionId, oneshot::Sender<Heir>)>>);

impl AtRest {
    fn list(&self) -> MutexGuard<'_, VecDeque<(ConnectionId, oneshot::Sender<Heir>)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Tells the connection longest at rest to go. What comes back gives its
    /// place once it is closed; `None` when no connection is at rest.
    fn dismiss_one(&self) -> Option<oneshot::Receiver<OwnedSemaphorePermit>> {
        loop {
            let (_, leave) = self.list().pop_front()?;
            let (heir, place) = oneshot::channel();
            if leave.send(heir).is_ok() {
                return Some(place);
            }
        }
    }

    /// `None` when the connection is not listed: it was told to go.
    fn take(&self, connection: ConnectionId) -> Option<oneshot::Sender<Heir>> {
        let mut list = self.list();
        let at = list.iter().position(|(c, _)| *c == connection)?;
        list.remove(at).map(|(_, leave)| leave)
    }
}

/// What a connection is doing. Only one that is receiving is timed, and only
/// one at rest may be told to go.
enum Doing {
    /// The head of a request has to be here by then.
    Receiving(tokio::time::Instant),
    /// The head is here. The body has its own deadline, and the answer none,
    /// which may come in parts with any time between them.
    Answering,
    /// The last of the answer is on its way to the client.
    Answered,
    AtRest,
}

struct Turn {
    doing: Doing,
    /// How much of the body of the request that is being answered has not
    /// been read.
    body: u64,
    /// Something of the next request came before the answer was written.
    ahead: bool,
    /// What tells this connection to go, kept here while it is not at rest.
    leave: Option<oneshot::Sender<Heir>>,
}

/// One client's connection, from request to answer to request.
struct Conversation {
    id: ConnectionId,
    at_rest: Arc<AtRest>,
    turn: Mutex<Turn>,
}

impl Conversation {
    fn turn(&self) -> MutexGuard<'_, Turn> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `bytes` came. How many of them may be read at once: none of a later
    /// request together with the end of the one before it, so that it is
    /// known here when one begins. A head ends with a line, and what follows
    /// it is a body of the length it stated (`converse` does not go on with a
    /// client that states none).
    fn came(&self, bytes: &[u8]) -> usize {
        let mut turn = self.turn();
        if turn.body > 0 {
            let of_body = bytes
                .len()
                .min(usize::try_from(turn.body).unwrap_or(usize::MAX));
            turn.body -= of_body as u64;
            return of_body;
        }
        match turn.doing {
            Doing::Receiving(_) => {}
            Doing::Answering | Doing::Answered => turn.ahead = true,
            Doing::AtRest => {
                turn.leave = self.at_rest.take(self.id);
                turn.doing = Doing::receiving();
            }
        }
        let line = bytes.iter().position(|b| *b == b'\n');
        line.map_or(bytes.len(), |end| end + 1)
    }

    /// The head of a request is here, and states a body of this length.
    fn asked(&self, body: u64) {
        let mut turn = self.turn();
        turn.doing = Doing::Answering;
        turn.body = body;
        turn.ahead = false;
    }

    /// hyper has the whole answer.
    fn answered(&self) {
        self.turn().doing = Doing::Answered;
    }

    /// Everything there was to write so far is written.
    fn written(&self) {
        let mut turn = self.turn();
        if !matches!(turn.doing, Doing::Answered) {
            return;
        }
        if turn.ahead {
            turn.doing = Doing::receiving();
            return;
        }
        turn.doing = Doing::AtRest;
        if let Some(leave) = turn.leave.take() {
            self.at_rest.list().push_back((self.id, leave));
        }
    }

    /// When the connection is closed if nothing changes until then.
    fn due(&self) -> Option<tokio::time::Instant> {
        match self.turn().doing {
            Doing::Receiving(by) => Some(by),
            Doing::Answering | Doing::Answered | Doing::AtRest => None,
        }
    }
}

impl Doing {
    fn receiving() -> Doing {
        Doing::Receiving(tokio::time::Instant::now() + HEADER_READ_TIMEOUT)
    }
}

impl Drop for Conversation {
    fn drop(&mut self) {
        self.at_rest.take(self.id);
    }
}

/// An answer's body, which tells the conversation when hyper has all of it:
/// hyper drops a body with its last frame, before it flushes that frame, and
/// one it sends nothing of at once.
struct Answer {
    body: Body,
    conversation: Arc<Conversation>,
}

impl hyper::body::Body for Answer {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        Pin::new(&mut self.body).poll_frame(cx)
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}

impl Drop for Answer {
    fn drop(&mut self) {
        self.conversation.answered();
    }
}

/// A client's stream as hyper reads and writes it, which tells the
/// conversation what comes and when what there was to write is written.
struct Told<'c, S> {
    stream: BufReader<S>,
    conversation: &'c Conversation,
}

impl<S: Unpin> Told<'_, S> {
    fn stream(self: Pin<&mut Self>) -> Pin<&mut BufReader<S>> {
        Pin::new(&mut self.get_mut().stream)
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Told<'_, S> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        into: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let told = self.get_mut();
        let mut stream = Pin::new(&mut told.stream);
        let bytes = ready!(stream.as_mut().poll_fill_buf(cx))?;
        let bytes = &bytes[..bytes.len().min(into.remaining())];
        // None is the end of the stream.
        if !bytes.is_empty() {
            let n = told.conversation.came(bytes);
            into.put_slice(&bytes[..n]);
            stream.consume(n);
        }
        Poll::Ready(Ok(()))
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncWrite for Told<'_, S> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        self.stream().poll_write(cx, bytes)
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[IoSlice<'_>],
    ) -> Poll<std::io::Result<usize>> {
        self.stream().poll_write_vectored(cx, bytes)
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    /// hyper flushes when it has nothing left to write, which between two
    /// parts of an answer is not its end.
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        ready!(self.as_mut().stream().poll_flush(cx))?;
        self.conversation.written();
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        self.stream().poll_shutdown(cx)
    }
}

async fn accept<H: ServerHandler + Send + 'static>(
    listener: Listener,
    state: Arc<State<H>>,
    max_connections: usize,
    shutdown: Arc<Notify>,
) {
    let permits = Arc::new(Semaphore::new(max_connections.max(1)));
    let at_rest = Arc::new(AtRest::default());
    macro_rules! serve {
        ($listener:expr) => {{
            let listener = $listener;
            loop {
                let stream = tokio::select! {
                    biased;
                    _ = shutdown.notified() => return,
                    conn = listener.accept() => match conn {
                        Ok((stream, _)) => stream,
                        Err(_) => {
                            // Out of descriptors, most likely. Waiting is
                            // what keeps this from spinning; the timer is
                            // there only while the fault lasts.
                            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                            continue;
                        }
                    },
                };
                // Counted from here, whatever the client then waits for.
                let by = tokio::time::Instant::now() + HEADER_READ_TIMEOUT;
                let (ours, place) = oneshot::channel();
                let place = match permits.clone().try_acquire_owned() {
                    Ok(permit) => {
                        let _ = ours.send(permit);
                        place
                    }
                    // Over the cap the connection is dropped, which closes
                    // it, unless one at rest makes room.
                    Err(_) => match at_rest.dismiss_one() {
                        Some(place) => place,
                        None => continue,
                    },
                };
                let (state, at_rest) = (state.clone(), at_rest.clone());
                tokio::spawn(async move {
                    let Ok(Ok(permit)) = timeout_at(by, place).await else {
                        return;
                    };
                    if let Some(heir) = converse(stream, &state, at_rest, by).await {
                        // One that waits no more leaves the place free.
                        let _ = heir.send(permit);
                    }
                });
            }
        }};
    }
    match listener {
        Listener::Tcp(l) => serve!(l),
        #[cfg(unix)]
        Listener::Unix(l) => serve!(l),
    }
}

/// Answers one connection's requests until its client leaves, a request does
/// not come in in time (the first has to by `by`), or its place is needed
/// while it is at rest: then it says who gets the place.
async fn converse<H: ServerHandler + Send + 'static>(
    stream: impl AsyncRead + AsyncWrite + Unpin,
    state: &State<H>,
    at_rest: Arc<AtRest>,
    by: tokio::time::Instant,
) -> Option<Heir> {
    let (leave, mut told_to_go) = oneshot::channel();
    let conversation = Arc::new(Conversation {
        id: ConnectionId::next(),
        at_rest,
        turn: Mutex::new(Turn {
            doing: Doing::Receiving(by),
            body: 0,
            ahead: false,
            leave: Some(leave),
        }),
    });
    let conversation = &conversation;
    let service = hyper::service::service_fn(|req: Request<Incoming>| {
        let length = req.body().size_hint().exact();
        conversation.asked(length.unwrap_or(0));
        CONNECTION.scope(conversation.id, async move {
            let mut response = answer(state, req).await;
            if length.is_none() {
                // Where such a body ends only hyper sees, so whether the next
                // request has begun would not be known.
                close_after(&mut response);
            }
            Ok::<_, Infallible>(response.map(|body| Answer {
                body,
                conversation: conversation.clone(),
            }))
        })
    });
    let stream = Told {
        stream: BufReader::new(stream),
        conversation,
    };
    let mut connection = pin!(
        hyper::server::conn::http1::Builder::new()
            // hyper starts this anew after each answer, and would wake the
            // thread to close a connection that is only at rest.
            .header_read_timeout(None)
            .serve_connection(TokioIo::new(stream), service)
    );
    let mut heir = None;
    // There only while a request is coming in: a timer that is not needed
    // would still wake the thread.
    let mut deadline = pin!(None::<Sleep>);
    poll_fn(|cx| {
        // Before anything is read: one that is told to go takes no more
        // requests.
        if heir.is_none()
            && let Poll::Ready(Ok(who)) = Pin::new(&mut told_to_go).poll(cx)
        {
            heir = Some(who);
            connection.as_mut().graceful_shutdown();
        }
        if connection.as_mut().poll(cx).is_ready() {
            return Poll::Ready(());
        }
        let Some(by) = conversation.due() else {
            deadline.set(None);
            return Poll::Pending;
        };
        if deadline.as_ref().as_pin_ref().map(|d| d.deadline()) != Some(by) {
            deadline.set(Some(sleep_until(by)));
        }
        match deadline.as_mut().as_pin_mut() {
            Some(deadline) => deadline.poll(cx),
            None => Poll::Pending,
        }
    })
    .await;
    heir
}

/// Closes the connection once `response` is written.
fn close_after(response: &mut Response<Body>) {
    response.headers_mut().insert(
        header::CONNECTION,
        header::HeaderValue::from_static("close"),
    );
}

fn refuse(status: StatusCode, code: &str, message: &str) -> Response<Body> {
    let body = serde_json::json!({ "error": { "code": code, "message": message } }).to_string();
    let mut response = Response::new(Full::new(Bytes::from(body)).boxed());
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/json"),
    );
    // Refusals can leave unread input, including an unauthenticated body.
    // Close rather than let draining that input retain a connection permit.
    close_after(&mut response);
    response
}

fn refuse_body(status: StatusCode, message: &str) -> Response<Body> {
    refuse(status, "invalid_request_body", message)
}

/// One request: is it from this machine, does it have the token, is it
/// within the rate, and only then what it asks.
async fn answer<H: ServerHandler + Send + 'static>(
    state: &State<H>,
    request: Request<Incoming>,
) -> Response<Body> {
    let text = |name: header::HeaderName| {
        request
            .headers()
            .get(name)
            .map(|v| v.to_str().unwrap_or("\u{0}"))
    };
    // A browser page on another site can reach 127.0.0.1 (by a name it
    // made resolve there, or plainly). It cannot choose these two headers.
    let host_ok = |h: &str| {
        if state.lan {
            crate::address_host(h, state.port)
        } else {
            crate::loopback_host(h, state.port)
        }
    };
    if !text(header::HOST).is_some_and(host_ok) {
        return refuse(
            StatusCode::FORBIDDEN,
            "forbidden_host",
            if state.lan {
                "this server answers only requests addressed to it by address, not by a name"
            } else {
                "this server answers only requests addressed to this machine (Host: 127.0.0.1)"
            },
        );
    }
    if text(header::ORIGIN).is_some_and(|o| !crate::loopback_origin(o)) {
        return refuse(
            StatusCode::FORBIDDEN,
            "forbidden_origin",
            "this server does not answer web pages from other sites",
        );
    }
    if !state.token.authorizes(text(header::AUTHORIZATION)) {
        let mut response = refuse(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "send the token of this start of the application as `Authorization: Bearer <token>`; \
             it is in the token file the application named when it started",
        );
        response.headers_mut().insert(
            header::WWW_AUTHENTICATE,
            header::HeaderValue::from_static("Bearer realm=\"ljos-mcp\""),
        );
        return response;
    }
    if !within_rate(&state.rate, Instant::now()) {
        let mut response = refuse(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            "too many calls in one second; wait a moment and ask again",
        );
        response
            .headers_mut()
            .insert(header::RETRY_AFTER, header::HeaderValue::from_static("1"));
        return response;
    }
    if request.uri().path() != MCP_PATH {
        return refuse(
            StatusCode::NOT_FOUND,
            "not_found",
            "the MCP endpoint of this server is /mcp",
        );
    }
    let (parts, body) = request.into_parts();
    if parts
        .headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .is_some_and(|n| n > MAX_REQUEST_BODY as u64)
    {
        return refuse_body(StatusCode::PAYLOAD_TOO_LARGE, "request body exceeds 1 MiB");
    }
    let body = match tokio::time::timeout(
        BODY_READ_TIMEOUT,
        Limited::new(body, MAX_REQUEST_BODY).collect(),
    )
    .await
    {
        Ok(Ok(body)) => body.to_bytes(),
        Ok(Err(error)) => {
            let status = if error.is::<http_body_util::LengthLimitError>() {
                StatusCode::PAYLOAD_TOO_LARGE
            } else {
                StatusCode::BAD_REQUEST
            };
            return refuse_body(status, "request body is invalid or exceeds 1 MiB");
        }
        Err(_) => {
            return refuse_body(
                StatusCode::REQUEST_TIMEOUT,
                "request body read exceeded 5 seconds",
            );
        }
    };
    state
        .service
        .handle(Request::from_parts(parts, Full::new(body)))
        .await
}

/// SIGINT and SIGTERM, awaited by the server's thread.
#[cfg(unix)]
struct Ends {
    interrupt: tokio::signal::unix::Signal,
    terminate: tokio::signal::unix::Signal,
}

#[cfg(unix)]
impl Ends {
    /// Must be called inside the runtime. `None` when the system will not
    /// say: the server then runs as it would without the wish.
    fn install() -> Option<Ends> {
        use tokio::signal::unix::{SignalKind, signal};
        Some(Ends {
            interrupt: signal(SignalKind::interrupt()).ok()?,
            terminate: signal(SignalKind::terminate()).ok()?,
        })
    }

    /// The exit status a shell reports for the signal that came.
    async fn wait(&mut self) -> i32 {
        tokio::select! {
            _ = self.interrupt.recv() => 128 + 2,
            _ = self.terminate.recv() => 128 + 15,
        }
    }
}

/// Ends the process the way the signal would have, without running exit
/// handlers or library destructors. They would run on this thread while
/// the window's thread still draws with what they free: the GL driver's
/// destructors did that and crashed the process on its way out.
#[cfg(unix)]
fn end(code: i32) -> ! {
    // SAFETY: `_exit` takes every thread down at once and reads nothing
    // of the process's state.
    unsafe { libc::_exit(code) }
}

/// Where there are no such signals the server has nothing to wait for.
#[cfg(not(unix))]
struct Ends;

#[cfg(not(unix))]
fn end(code: i32) -> ! {
    std::process::exit(code)
}

#[cfg(not(unix))]
impl Ends {
    fn install() -> Option<Ends> {
        None
    }

    async fn wait(&mut self) -> i32 {
        std::future::pending().await
    }
}

/// Counts a call at `now` against the rate. A lock poisoned by a panic
/// still holds the calls counted so far, which are as good as ever: the
/// limit goes on rather than letting every call through.
fn within_rate(rate: &Mutex<RateLimit>, now: Instant) -> bool {
    rate.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .allow(now)
}

#[cfg(test)]
mod tests {
    use rmcp::model::{CallToolRequestParams, CallToolResponse, CallToolResult, ErrorData};
    use rmcp::{RoleServer, service::RequestContext};
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::TcpStream;

    use super::*;

    const CALL: &str = r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"parts","arguments":{}}}"#;
    const PING: &str = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;

    /// Answers a call in two parts, a notification and the result, which
    /// waits until it is let go. No surface can: it has nothing to send with.
    #[derive(Clone)]
    struct InParts(Arc<Notify>);

    impl ServerHandler for InParts {
        async fn call_tool(
            &self,
            _request: CallToolRequestParams,
            context: RequestContext<RoleServer>,
        ) -> Result<CallToolResponse, ErrorData> {
            context.peer.notify_tool_list_changed().await.unwrap();
            self.0.notified().await;
            Ok(CallToolResult::success(Vec::new()).into())
        }
    }

    /// A server of [`InParts`] on the runtime of the test that asks.
    struct Parts {
        addr: SocketAddr,
        headers: String,
        rest: Arc<Notify>,
    }

    impl Parts {
        async fn serve(max_connections: usize) -> Parts {
            let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
                .await
                .unwrap();
            let addr = listener.local_addr().unwrap();
            let token = Token::generate().unwrap();
            let headers = format!(
                "Host: {addr}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\n\
                 Accept: application/json, text/event-stream\r\n",
                token.as_str()
            );
            let rest = Arc::new(Notify::new());
            let handler = InParts(rest.clone());
            let state = Arc::new(State {
                token,
                port: Some(addr.port()),
                lan: false,
                rate: Mutex::new(RateLimit::per_second(100)),
                service: stateless(move || handler.clone()),
            });
            let listener = Listener::Tcp(listener);
            tokio::spawn(accept(
                listener,
                state,
                max_connections,
                Arc::new(Notify::new()),
            ));
            Parts {
                addr,
                headers,
                rest,
            }
        }

        async fn connect(&self) -> Client {
            Client {
                stream: TcpStream::connect(self.addr).await.unwrap(),
                came: String::new(),
            }
        }

        fn request(&self, body: &str) -> String {
            let (headers, length) = (&self.headers, body.len());
            format!("POST /mcp HTTP/1.1\r\n{headers}Content-Length: {length}\r\n\r\n{body}")
        }

        async fn ping(&self, client: &mut Client) -> bool {
            client.write(&self.request(PING)).await;
            client.reads(r#""result":{}}"#).await
        }
    }

    struct Client {
        stream: TcpStream,
        came: String,
    }

    impl Client {
        async fn write(&mut self, text: &str) {
            self.stream.write_all(text.as_bytes()).await.unwrap();
        }

        /// Reads up to and with `text`; false when the server closed the
        /// connection before it.
        async fn reads(&mut self, text: &str) -> bool {
            loop {
                if let Some(at) = self.came.find(text) {
                    self.came.drain(..at + text.len());
                    return true;
                }
                let mut more = [0; 4096];
                let read = self.stream.read(&mut more);
                match tokio::time::timeout(HEADER_READ_TIMEOUT * 2, read).await {
                    Ok(Ok(0) | Err(_)) => return false,
                    Ok(Ok(n)) => self.came.push_str(std::str::from_utf8(&more[..n]).unwrap()),
                    Err(_) => panic!("neither {text:?} nor a close: {:?}", self.came),
                }
            }
        }

        /// The first part of an answer in parts.
        async fn begins(&mut self) -> bool {
            self.reads("notifications/tools/list_changed").await
        }

        /// The other part, and the end of the body.
        async fn ends(&mut self) -> bool {
            self.reads(r#""result""#).await && self.reads("\r\n0\r\n\r\n").await
        }
    }

    #[tokio::test]
    async fn a_connection_between_two_parts_of_its_answer_is_not_at_rest() {
        let server = Parts::serve(2).await;
        let mut parts = server.connect().await;
        parts.write(&server.request(CALL)).await;
        assert!(parts.begins().await);
        let mut rests = server.connect().await;
        assert!(server.ping(&mut rests).await);
        let mut comes = server.connect().await;
        assert!(
            server.ping(&mut comes).await,
            "the client that came waited for the answer in parts"
        );
        assert!(!rests.reads("HTTP").await, "the one at rest was not closed");
        server.rest.notify_one();
        assert!(parts.ends().await, "the answer was cut");
        // Its answer has ended, so it is at rest like any other.
        assert!(server.ping(&mut comes).await);
        assert!(server.ping(&mut server.connect().await).await);
        assert!(!parts.reads("HTTP").await, "it was not closed for another");
    }

    #[tokio::test]
    async fn a_request_that_begins_during_an_answer_in_parts_does_not_cut_it() {
        let server = Parts::serve(1).await;
        let mut client = server.connect().await;
        client.write(&server.request(CALL)).await;
        assert!(client.begins().await);
        let next = server.request(PING);
        let (begins, goes_on) = next.split_at(20);
        client.write(begins).await;
        // As long as a head may take, were it timed.
        tokio::time::sleep(HEADER_READ_TIMEOUT + Duration::from_millis(500)).await;
        server.rest.notify_one();
        assert!(client.ends().await, "the answer was cut");
        client.write(goes_on).await;
        assert!(client.reads(r#""result":{}}"#).await);
    }

    #[test]
    fn a_poisoned_rate_still_limits() {
        let rate = Mutex::new(RateLimit::per_second(2));
        let _ = std::panic::catch_unwind(|| {
            let _held = rate.lock().unwrap();
            panic!("poisons the lock");
        });
        assert!(rate.is_poisoned());
        let now = Instant::now();
        assert!(within_rate(&rate, now));
        assert!(within_rate(&rate, now));
        assert!(
            !within_rate(&rate, now),
            "the third call in a second is refused"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_listener_the_runtime_cannot_take_is_an_error() {
        use std::os::fd::{FromRawFd as _, IntoRawFd as _};
        // epoll refuses a regular file, as it would any descriptor the
        // runtime cannot wait on.
        let file = tempfile::tempfile().unwrap();
        let not_a_socket = unsafe { std::net::TcpListener::from_raw_fd(file.into_raw_fd()) };
        not_a_socket.set_nonblocking(true).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let _in_runtime = runtime.enter();
        assert!(StdListener::Tcp(not_a_socket).into_tokio().is_err());
    }

    #[test]
    fn a_server_that_panicked_says_so_when_stopped() {
        let mut server = HttpServer {
            url: String::new(),
            addr: None,
            token: Token::generate().unwrap(),
            token_file: None,
            socket: None,
            warning: None,
            shutdown: Arc::new(Notify::new()),
            thread: Some(std::thread::spawn(|| panic!("the serving went wrong"))),
        };
        let stopped = server.stop();
        assert!(
            matches!(&stopped, Err(HttpError::Panicked(m)) if m == "the serving went wrong"),
            "{stopped:?}"
        );
        assert!(server.stop().is_ok(), "a second stop has nothing to report");
    }
}
