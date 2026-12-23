//! A web server of the scenario's own, on the loopback interface: what an
//! application fetches over HTTP comes from here, never from the internet.
//! Both backends reach it (`qml6` is another process), so it listens on a
//! real port and answers each connection on a thread of its own. It stops
//! with the scenario, ending every connection still open.
//!
//! The QML names it as `$SERVER`, which a scenario's files have replaced
//! by `http://127.0.0.1:<port>` before they are loaded. The port is one no
//! server before it in the process had: the web engine is the process's,
//! and what a page's origin was granted or refused stays with that origin
//! until the process ends, so a scenario never meets an earlier one's
//! answers.
//!
//! `/echo` answers any method with what it was sent, for a script that
//! sends requests of its own (XMLHttpRequest): the method, the
//! content type and the `x-` headers, one per line by name, a blank line, then
//! the body. `/headers` answers with every header it was sent, the same
//! way. `/status/<code>/<reason>` answers that status, with that reason
//! phrase (`%20` a space) and no body. `/loop` redirects to itself, a
//! redirect that never ends. `/refused` redirects to a loopback port the
//! server holds and never listens on, so the browser's connection is
//! refused, as by a server that has gone. `/held` is never answered: the
//! connection stays open, the page loading, until the server stops, so a
//! scenario can replace a load that is still going. `/held-once/<file>` is
//! held like that the first time it is asked for, and is the file from then
//! on, so a scenario sees a page asked for again come. `/when-held/<file>`
//! is the file too, answered once that first request is held, so a scenario
//! knows the page was asked for. Both count each browser by itself, and
//! each run of the scenario on Qt anew.
//!
//! The same port speaks WebSocket (RFC 6455), as `$WS_SERVER`, which stands
//! for `ws://127.0.0.1:<port>`: `/echo` sends back every message it gets, a
//! text one as text and bytes as bytes, and closes the connection when the
//! text is `bye`; it agrees to the first subprotocol the client asks for,
//! and answers a ping with a pong of the same payload. `/plain` is the
//! same but agrees to no subprotocol, whatever the client asks for. Any
//! other path refuses the handshake with a 404.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

/// What the QML writes for the server's address.
pub const PLACEHOLDER: &str = "$SERVER";
/// What the QML writes for the server's address as a WebSocket's.
pub const WS_PLACEHOLDER: &str = "$WS_SERVER";

/// The path that redirects to itself.
const LOOP: &str = "/loop";
/// The path that redirects to a port that refuses.
const REFUSED: &str = "/refused";
/// The path never answered while the server runs.
const HELD: &str = "/held";
/// What stands before a file whose first request is never answered.
const HELD_ONCE: &str = "/held-once";
/// What stands before a file answered once its first request under
/// [`HELD_ONCE`] is held.
const WHEN_HELD: &str = "/when-held";

type Files = Arc<Mutex<HashMap<String, Body>>>;

#[derive(Clone, Debug)]
enum Body {
    Bytes(Vec<u8>),
    Repeated(usize, Vec<u8>),
}

#[derive(Debug)]
pub struct WebServer {
    port: u16,
    files: Files,
    stop: Arc<AtomicBool>,
    held: Arc<Held>,
    open: Arc<Open>,
    thread: Option<JoinHandle<()>>,
}

/// Connections being answered, each on a thread of its own: Chromium opens
/// connections ahead of the requests it may send, and keeps some it never
/// sends one on, so one waited on alone would keep every other request,
/// and the server's stopping, waiting behind it.
#[derive(Debug, Default)]
struct Open {
    /// A handle on each connection while it is answered, to end it when the
    /// server stops; let go once answered, so the connection closes when
    /// its answer (or [`Held`]) drops it.
    answering: Mutex<HashMap<u64, TcpStream>>,
    next: std::sync::atomic::AtomicU64,
    threads: Mutex<Vec<JoinHandle<()>>>,
}

impl Open {
    fn answer(self: &Arc<Self>, stream: TcpStream, files: &Files, refused: &str, held: &Arc<Held>) {
        let Ok(own) = stream.try_clone() else {
            return;
        };
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        self.answering
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id, own);
        let (files, refused, held, open) = (
            Arc::clone(files),
            refused.to_owned(),
            Arc::clone(held),
            Arc::clone(self),
        );
        let thread = std::thread::Builder::new()
            .name("ljos-bdd-web-answer".to_owned())
            .spawn(move || {
                answer(stream, &files, &refused, &held);
                open.answering
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&id);
            });
        let mut threads = self.threads.lock().unwrap_or_else(PoisonError::into_inner);
        threads.retain(|thread| !thread.is_finished());
        match thread {
            Ok(thread) => threads.push(thread),
            Err(_) => {
                self.answering
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&id);
            }
        }
    }

    /// Ends every connection still being answered, a request read or not,
    /// and waits for each thread to see it end.
    fn close(&self) -> Option<Box<dyn std::any::Any + Send>> {
        for stream in self
            .answering
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
        {
            let _ = stream.shutdown(Shutdown::Both);
        }
        let threads =
            std::mem::take(&mut *self.threads.lock().unwrap_or_else(PoisonError::into_inner));
        let mut panic = None;
        for thread in threads {
            if let Err(why) = thread.join() {
                panic.get_or_insert(why);
            }
        }
        panic
    }
}

/// Connections to [`HELD`], each waited out on a thread of its own so the
/// server goes on answering the rest, until the server lets them go.
#[derive(Debug, Default)]
pub(crate) struct Held {
    holding: Mutex<Holding>,
    /// Told of each change to `holding` something may wait for.
    changed: Condvar,
    threads: Mutex<Vec<JoinHandle<()>>>,
}

#[derive(Debug, Default)]
struct Holding {
    /// The server lets every connection go, and holds no more.
    released: bool,
    /// The files under [`HELD_ONCE`] that were asked for, each with the
    /// browser that did, by its `user-agent`: a scenario runs on two at once.
    once: HashSet<(String, String)>,
}

impl Held {
    fn holding(&self) -> MutexGuard<'_, Holding> {
        self.holding.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether `browser` asks for `file` under [`HELD_ONCE`] for the first
    /// time.
    pub(crate) fn first(&self, browser: &str, file: &str) -> bool {
        let first = self
            .holding()
            .once
            .insert((browser.to_owned(), file.to_owned()));
        self.changed.notify_all();
        first
    }

    /// Waits until `browser` asked for `file` under [`HELD_ONCE`]; false when
    /// the server went first.
    fn asked(&self, browser: &str, file: &str) -> bool {
        let wanted = (browser.to_owned(), file.to_owned());
        let holding = self
            .changed
            .wait_while(self.holding(), |h| !h.released && !h.once.contains(&wanted))
            .unwrap_or_else(PoisonError::into_inner);
        !holding.released
    }

    /// The browsers whose `user-agent` names `engine` have asked for nothing
    /// yet: the scenario runs on them from its start again.
    pub(crate) fn forget(&self, engine: &str) {
        self.holding()
            .once
            .retain(|(browser, _)| !browser.contains(engine));
    }

    fn hold(self: &Arc<Self>, stream: TcpStream) {
        // Looked at, and the thread listed, under the lock `release` takes,
        // so no thread is listed after the list was taken to be joined.
        let holding = self.holding();
        if holding.released {
            // The server has gone: closed with no answer at once.
            return;
        }
        let held = Arc::clone(self);
        let thread = std::thread::Builder::new()
            .name("ljos-bdd-web-held".to_owned())
            .spawn(move || {
                let _released = held
                    .changed
                    .wait_while(held.holding(), |h| !h.released)
                    .unwrap_or_else(PoisonError::into_inner);
                // Closed with no answer, as by a server that went.
                drop(stream);
            });
        if let Ok(thread) = thread {
            self.threads
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(thread);
        }
        drop(holding);
    }

    fn release(&self) {
        let threads = {
            let mut holding = self.holding();
            holding.released = true;
            self.changed.notify_all();
            std::mem::take(&mut *self.threads.lock().unwrap_or_else(PoisonError::into_inner))
        };
        for thread in threads {
            let _ = thread.join();
        }
    }
}

impl WebServer {
    /// Starts listening on a port the system picks.
    ///
    /// # Errors
    /// No port could be had.
    pub fn start() -> Result<Self, String> {
        let (listener, port) = listen_on_a_new_port()?;
        let refusing = Refusing::bind()?;
        let refused = format!("http://127.0.0.1:{}/", refusing.port);
        let files = Files::default();
        let stop = Arc::new(AtomicBool::new(false));
        let held = Arc::new(Held::default());
        let open = Arc::new(Open::default());
        let thread = {
            let (files, stop, held, open) = (
                Arc::clone(&files),
                Arc::clone(&stop),
                Arc::clone(&held),
                Arc::clone(&open),
            );
            std::thread::Builder::new()
                .name("ljos-bdd-web".to_owned())
                .spawn(move || {
                    // Held, unlistened, for as long as the server runs.
                    let _refusing = refusing;
                    for stream in listener.incoming() {
                        if stop.load(Ordering::Acquire) {
                            break;
                        }
                        if let Ok(stream) = stream {
                            open.answer(stream, &files, &refused, &held);
                        }
                    }
                })
                .map_err(|e| format!("the scenario's web server cannot start: {e}"))?
        };
        Ok(Self {
            port,
            files,
            stop,
            held,
            open,
            thread: Some(thread),
        })
    }

    /// `http://127.0.0.1:<port>`, what [`PLACEHOLDER`] stands for.
    pub fn address(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// What was asked for under [`HELD_ONCE`], for a backend that runs the
    /// scenario from its start more than once.
    pub(crate) fn held(&self) -> Arc<Held> {
        Arc::clone(&self.held)
    }

    /// `ws://127.0.0.1:<port>`, what [`WS_PLACEHOLDER`] stands for.
    pub fn ws_address(&self) -> String {
        format!("ws://127.0.0.1:{}", self.port)
    }

    /// Streams a synthetic body without allocating its total length.
    pub fn stream_bytes(&self, name: &str, count: usize) {
        self.put(name, Body::Repeated(count, Vec::new()));
    }

    /// Streams a short prefix followed by zero bytes.
    pub fn stream_prefixed_bytes(&self, name: &str, count: usize, prefix: Vec<u8>) {
        self.put(name, Body::Repeated(count, prefix));
    }

    /// From now on `/name` answers `bytes`.
    pub fn serve(&self, name: &str, bytes: Vec<u8>) {
        self.put(name, Body::Bytes(bytes));
    }

    fn put(&self, name: &str, body: Body) {
        self.files
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(format!("/{}", name.trim_start_matches('/')), body);
    }
}

impl Drop for WebServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        // The thread waits in `accept`: one more connection wakes it to
        // see that it is to stop.
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        let joined = self.thread.take().map(JoinHandle::join);
        // After the server is gone: nothing more is held from then on.
        self.held.release();
        let answering = self.open.close();
        // A server that panicked fails the scenario that used it, unless
        // that scenario is failing already.
        let panic = match joined {
            Some(Err(panic)) => Some(panic),
            _ => answering,
        };
        if let Some(panic) = panic
            && !std::thread::panicking()
        {
            std::panic::resume_unwind(panic);
        }
    }
}

/// Every port a server of this process has listened on.
static HAD: Mutex<BTreeSet<u16>> = Mutex::new(BTreeSet::new());

/// A loopback port no server before has had (see the module's docs). The
/// system gives a port back soon after it is let go, so one had before is
/// held until a new one comes, and is not given again meanwhile.
fn listen_on_a_new_port() -> Result<(TcpListener, u16), String> {
    let mut had = HAD.lock().unwrap_or_else(PoisonError::into_inner);
    let mut held = Vec::new();
    loop {
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("the scenario's web server cannot listen: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("the scenario's web server has no address: {e}"))?
            .port();
        if had.insert(port) {
            return Ok((listener, port));
        }
        held.push(listener);
    }
}

/// A loopback port bound and never listened on: nobody else can have it,
/// and every connection to it is refused.
#[derive(Debug)]
struct Refusing {
    port: u16,
    #[cfg(unix)]
    _socket: std::os::fd::OwnedFd,
}

impl Refusing {
    #[cfg(unix)]
    fn bind() -> Result<Self, String> {
        use std::os::fd::{AsRawFd as _, FromRawFd as _, OwnedFd};
        let fail = |what: &str| {
            format!(
                "the scenario's refusing port: {what}: {}",
                std::io::Error::last_os_error()
            )
        };
        // SAFETY: a new socket whose descriptor `OwnedFd` owns from here.
        let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0) };
        if fd < 0 {
            return Err(fail("socket"));
        }
        // SAFETY: `fd` is a socket just made and owned by nothing else.
        let socket = unsafe { OwnedFd::from_raw_fd(fd) };
        // SAFETY: all zeroes is a valid `sockaddr_in`.
        let mut addr: libc::sockaddr_in = unsafe { std::mem::zeroed() };
        addr.sin_family = libc::AF_INET as libc::sa_family_t;
        addr.sin_addr.s_addr = u32::from(std::net::Ipv4Addr::LOCALHOST).to_be();
        let mut len = std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t;
        // SAFETY: `addr` is a `sockaddr_in` of `len` bytes, read and
        // written by the calls only while they run.
        unsafe {
            if libc::bind(socket.as_raw_fd(), (&raw const addr).cast(), len) != 0 {
                return Err(fail("bind"));
            }
            if libc::getsockname(socket.as_raw_fd(), (&raw mut addr).cast(), &mut len) != 0 {
                return Err(fail("getsockname"));
            }
        }
        Ok(Self {
            port: u16::from_be(addr.sin_port),
            _socket: socket,
        })
    }

    // Without a socket left unlistened: a port that was free a moment ago.
    #[cfg(not(unix))]
    fn bind() -> Result<Self, String> {
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .map_err(|e| format!("the scenario's refusing port: {e}"))?
            .port();
        Ok(Self { port })
    }
}

/// Answers a WebSocket handshake: `/echo` agrees to the first subprotocol
/// the client asks for and sends every message back until the client
/// closes or sends `bye`; `/plain` does the same but agrees to no
/// subprotocol; any other path is refused.
fn websocket(mut stream: TcpStream, path: &str, headers: &[(String, String)]) {
    use tungstenite::{Message, protocol::Role};
    let key = headers
        .iter()
        .find(|(name, _)| name == "sec-websocket-key")
        .map(|(_, value)| value.as_str());
    let Some(key) = key.filter(|_| path == "/echo" || path == "/plain") else {
        let _ = stream
            .write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
        return;
    };
    let accept = tungstenite::handshake::derive_accept_key(key.as_bytes());
    let protocol = headers
        .iter()
        .filter(|(name, _)| name == "sec-websocket-protocol" && path == "/echo")
        .flat_map(|(_, value)| value.split(','))
        .map(str::trim)
        .find(|p| !p.is_empty())
        .map(|p| format!("sec-websocket-protocol: {p}\r\n"))
        .unwrap_or_default();
    let handshake = format!(
        "HTTP/1.1 101 Switching Protocols\r\nupgrade: websocket\r\nconnection: Upgrade\r\nsec-websocket-accept: {accept}\r\n{protocol}\r\n"
    );
    if stream.write_all(handshake.as_bytes()).is_err() {
        return;
    }
    // Open for as long as the client keeps it, or until the server stops
    // and shuts it down.
    let _ = stream.set_read_timeout(None);
    let mut ws = tungstenite::WebSocket::from_raw_socket(stream, Role::Server, None);
    loop {
        match ws.read() {
            Ok(Message::Text(text)) if text.as_str() == "bye" => {
                // The client's answering close frame ends the loop.
                if ws.close(None).is_err() {
                    return;
                }
            }
            Ok(message @ (Message::Text(_) | Message::Binary(_))) => {
                if ws.send(message).is_err() {
                    return;
                }
            }
            // Pings are answered, and a close frame answered, by tungstenite.
            Ok(_) => {}
            Err(_) => return,
        }
    }
}

/// Reads one request and answers it: the file, what `/echo` or `/headers`
/// was sent, the status `/status/…` names, `/loop` itself again, `/refused`
/// the refusing port, or 404 for a name nobody served. The connection
/// closes after it; `/held`, and the first request for a file under
/// `/held-once`, is kept open, unanswered, until the server stops. One for
/// a file under `/when-held` waits for that first request.
fn answer(stream: TcpStream, files: &Files, refused: &str, held: &Arc<Held>) {
    // A browser opens connections ahead of need and may never send on
    // them; waiting on one for ever would stall every later request and
    // the server's own stop.
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
    let mut reader = BufReader::new(&stream);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let mut words = line.split_whitespace();
    let method = words.next().unwrap_or("GET").to_owned();
    let path = words.next().unwrap_or("/");
    let mut path = path.split(['?', '#']).next().unwrap_or(path).to_owned();
    let mut headers = Vec::new();
    loop {
        let mut header = String::new();
        match reader.read_line(&mut header) {
            // A connection that stops partway through its headers sent no
            // request to answer.
            Ok(0) | Err(_) => return,
            Ok(_) if header.trim().is_empty() => break,
            Ok(_) => {
                if let Some((name, value)) = header.split_once(':') {
                    headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
                }
            }
        }
    }
    if headers
        .iter()
        .any(|(name, value)| name == "upgrade" && value.eq_ignore_ascii_case("websocket"))
    {
        // A client sends no frame before the handshake's answer, so the
        // reader holds nothing of the connection's that is lost here.
        drop(reader);
        websocket(stream, &path, &headers);
        return;
    }
    let length = headers
        .iter()
        .find(|(name, _)| name == "content-length")
        .and_then(|(_, value)| value.parse::<u64>().ok())
        .unwrap_or(0);
    let mut sent = Vec::new();
    if (&mut reader).take(length).read_to_end(&mut sent).is_err() {
        return;
    }
    drop(reader);
    if path == HELD {
        held.hold(stream);
        return;
    }
    let browser = headers
        .iter()
        .find(|(name, _)| name == "user-agent")
        .map(|(_, value)| value.clone())
        .unwrap_or_default();
    if let Some(file) = path.strip_prefix(HELD_ONCE).filter(|f| f.starts_with('/')) {
        if held.first(&browser, file) {
            held.hold(stream);
            return;
        }
        path = file.to_owned();
    } else if let Some(file) = path.strip_prefix(WHEN_HELD).filter(|f| f.starts_with('/')) {
        if !held.asked(&browser, file) {
            return;
        }
        path = file.to_owned();
    }
    // By name: clients send headers in orders of their own.
    headers.sort();
    let mut location = "";
    let (status, content_type, body) = if path == LOOP || path == REFUSED {
        location = if path == LOOP { LOOP } else { refused };
        ("302 Found".to_owned(), "text/plain", Vec::new())
    } else if path == "/echo" {
        let mut text = format!("{method}\n");
        for (name, value) in &headers {
            if name == "content-type" || name.starts_with("x-") {
                text.push_str(&format!("{name}: {value}\n"));
            }
        }
        text.push('\n');
        let mut body = text.into_bytes();
        body.extend_from_slice(&sent);
        ("200 OK".to_owned(), "text/plain", body)
    } else if path == "/headers" {
        let text: String = headers
            .iter()
            .map(|(name, value)| format!("{name}: {value}\n"))
            .collect();
        ("200 OK".to_owned(), "text/plain", text.into_bytes())
    } else if let Some(status) = path
        .strip_prefix("/status/")
        .and_then(|rest| rest.split_once('/'))
        .filter(|(code, _)| code.len() == 3 && code.bytes().all(|b| b.is_ascii_digit()))
    {
        let (code, reason) = status;
        let status = format!("{code} {}", reason.replace("%20", " "));
        (status, "text/plain", Vec::new())
    } else {
        let served = files
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&path)
            .cloned();
        if let Some(Body::Repeated(count, prefix)) = served {
            let mut stream = &stream;
            let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(5)));
            let mime = if path.ends_with(".mjpeg") {
                "video/x-motion-jpeg"
            } else if path.ends_with(".h264") {
                "video/h264"
            } else {
                "video/mp4"
            };
            if write!(stream, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Type: {mime}\r\nConnection: close\r\n\r\n").is_err() { return; }
            if !prefix.is_empty()
                && write!(stream, "{:x}\r\n", prefix.len())
                    .and_then(|()| stream.write_all(&prefix))
                    .and_then(|()| stream.write_all(b"\r\n"))
                    .is_err()
            {
                return;
            }
            let piece = [0u8; 8192];
            let mut remaining = count;
            while remaining > 0 {
                let n = remaining.min(piece.len());
                if write!(stream, "{n:x}\r\n")
                    .and_then(|()| stream.write_all(&piece[..n]))
                    .and_then(|()| stream.write_all(b"\r\n"))
                    .is_err()
                {
                    return;
                }
                remaining -= n;
            }
            let _ = stream.write_all(b"0\r\n\r\n");
            return;
        }
        match served {
            Some(Body::Bytes(bytes)) => ("200 OK".to_owned(), content_type_of(&path), bytes),
            Some(Body::Repeated(..)) => unreachable!(),
            None => (
                "404 Not Found".to_owned(),
                "text/plain",
                b"Not Found".to_vec(),
            ),
        }
    };
    let location = if location.is_empty() {
        String::new()
    } else {
        format!("Location: {location}\r\n")
    };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Type: {content_type}\r\n{location}Connection: close\r\n\r\n",
        body.len()
    );
    let mut stream = &stream;
    let _ = stream.write_all(head.as_bytes());
    if method != "HEAD" {
        let _ = stream.write_all(&body);
    }
    let _ = stream.flush();
    let _ = stream.shutdown(Shutdown::Write);
}

/// What a file is said to be, by its suffix: text a script reads by its
/// type, and bytes for the rest (images and media are told by their bytes).
fn content_type_of(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, suffix)| suffix) {
        Some("json") => "application/json",
        Some("txt") => "text/plain",
        Some("xml") => "text/xml",
        Some("html") => "text/html",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(server: &WebServer, path: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
        write!(stream, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        reply
    }

    #[test]
    fn no_two_servers_of_a_process_have_the_same_origin() {
        // The system hands a port let go back within a few hundred.
        let mut had = std::collections::HashSet::new();
        for _ in 0..1000 {
            let server = WebServer::start().unwrap();
            assert!(
                had.insert(server.port),
                "a server had port {} again",
                server.port
            );
        }
    }

    #[test]
    fn a_connection_that_sends_nothing_keeps_neither_answers_nor_stopping_waiting() {
        let server = WebServer::start().unwrap();
        server.serve("a.txt", b"hello".to_vec());
        // As Chromium opens one ahead of a request it never sends.
        let silent = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
        let reply = get(&server, "/a.txt");
        assert!(reply.ends_with("\r\n\r\nhello"), "{reply}");
        let (stopped, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            drop(server);
            let _ = stopped.send(());
        });
        assert!(
            told.recv_timeout(std::time::Duration::from_secs(10))
                .is_ok(),
            "the server did not stop while a connection had sent it nothing"
        );
        let mut rest = Vec::new();
        let read = (&silent).read_to_end(&mut rest);
        assert!(
            matches!(read, Ok(0)) || read.is_err(),
            "the silent connection was ended: {read:?} {rest:?}"
        );
    }

    #[test]
    fn a_connection_that_sends_nothing_is_let_go_while_the_server_runs() {
        let server = WebServer::start().unwrap();
        let silent = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
        silent
            .set_read_timeout(Some(std::time::Duration::from_secs(10)))
            .unwrap();
        let mut rest = Vec::new();
        let read = (&silent).read_to_end(&mut rest);
        assert!(
            matches!(read, Ok(0)),
            "the silent connection was not let go: {read:?} {rest:?}"
        );
        drop(server);
    }

    #[test]
    fn a_streamed_body_ends_without_another_request() {
        let server = WebServer::start().unwrap();
        server.stream_bytes("a.mp4", 1);
        let mut stream = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(10)))
            .unwrap();
        write!(stream, "GET /a.mp4 HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut reply = Vec::new();
        let read = stream.read_to_end(&mut reply);
        assert!(read.is_ok(), "the connection was not closed: {read:?}");
        assert!(
            reply.ends_with(b"0\r\n\r\n"),
            "{}",
            String::from_utf8_lossy(&reply)
        );
    }

    #[test]
    fn serves_what_it_was_given_and_nothing_else() {
        let server = WebServer::start().unwrap();
        server.serve("a.txt", b"hello".to_vec());
        let reply = get(&server, "/a.txt");
        assert!(reply.starts_with("HTTP/1.1 200 OK\r\n"), "{reply}");
        assert!(reply.ends_with("\r\n\r\nhello"), "{reply}");
        assert!(get(&server, "/b.txt").starts_with("HTTP/1.1 404 Not Found\r\n"));
    }

    #[test]
    fn headers_answers_with_every_header_and_status_with_its_reason() {
        let server = WebServer::start().unwrap();
        let reply = get(&server, "/headers");
        assert!(reply.ends_with("\r\n\r\nhost: x\n"), "{reply}");
        let reply = get(&server, "/status/418/Short%20and%20Stout");
        assert!(
            reply.starts_with("HTTP/1.1 418 Short and Stout\r\n"),
            "{reply}"
        );
        assert!(reply.contains("Content-Length: 0\r\n"), "{reply}");
        assert!(get(&server, "/status/x/y").starts_with("HTTP/1.1 404 Not Found\r\n"));
    }

    #[test]
    fn refused_redirects_to_a_port_that_refuses() {
        let server = WebServer::start().unwrap();
        let reply = get(&server, "/refused");
        assert!(reply.starts_with("HTTP/1.1 302 Found\r\n"), "{reply}");
        let port: u16 = reply
            .split("\r\nLocation: http://127.0.0.1:")
            .nth(1)
            .and_then(|rest| rest.split('/').next())
            .and_then(|port| port.parse().ok())
            .unwrap_or_else(|| panic!("no loopback Location: {reply}"));
        let refused = TcpStream::connect(("127.0.0.1", port)).unwrap_err();
        assert_eq!(refused.kind(), std::io::ErrorKind::ConnectionRefused);
    }

    #[test]
    fn held_is_never_answered_while_the_rest_are() {
        let server = WebServer::start().unwrap();
        server.serve("page.html", b"page".to_vec());
        let mut held = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
        held.write_all(b"GET /held HTTP/1.1\r\n\r\n").unwrap();
        // Answered while the first is held: the server goes on.
        assert!(get(&server, "/page.html").ends_with("page"));
        held.set_read_timeout(Some(std::time::Duration::from_millis(200)))
            .unwrap();
        let waited = held.read(&mut [0u8; 1]).unwrap_err();
        assert!(
            matches!(
                waited.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            ),
            "{waited}"
        );
        drop(server);
        held.set_read_timeout(None).unwrap();
        let mut rest = Vec::new();
        held.read_to_end(&mut rest).unwrap();
        assert!(rest.is_empty(), "closed with no answer");
    }

    #[test]
    fn a_file_held_once_is_answered_from_the_second_request_on() {
        let server = WebServer::start().unwrap();
        server.serve("page.html", b"page".to_vec());
        let mut held = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
        held.write_all(b"GET /held-once/page.html HTTP/1.1\r\n\r\n")
            .unwrap();
        // Waited for: which of two requests is the first is known.
        until_held(&server, "/page.html");
        for _ in 0..2 {
            let reply = get(&server, "/held-once/page.html");
            assert!(reply.contains("Content-Type: text/html\r\n"), "{reply}");
            assert!(reply.ends_with("page"), "{reply}");
        }
        assert!(get(&server, "/page.html").ends_with("page"));
        held.set_read_timeout(Some(std::time::Duration::from_millis(200)))
            .unwrap();
        held.read(&mut [0u8; 1]).unwrap_err();
    }

    /// Waits until a request for `file` under [`HELD_ONCE`] is held.
    fn until_held(server: &WebServer, file: &str) {
        let (_holding, waited) = server
            .held
            .changed
            .wait_timeout_while(
                server.held.holding(),
                std::time::Duration::from_secs(10),
                |h| !h.once.iter().any(|(_, f)| f == file),
            )
            .unwrap();
        assert!(!waited.timed_out(), "{file} was not asked for");
    }

    #[test]
    fn a_file_for_when_another_is_held_comes_once_it_is() {
        let server = WebServer::start().unwrap();
        server.serve("page.html", b"page".to_vec());
        let ask = |path: &str, browser: &str| {
            let mut stream = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(10)))
                .unwrap();
            write!(
                stream,
                "GET {path} HTTP/1.1\r\nUser-Agent: {browser}\r\n\r\n"
            )
            .unwrap();
            stream
        };
        let mut told = ask("/when-held/page.html", "one");
        // Another browser's request is not the one waited for.
        let _other = ask("/held-once/page.html", "two");
        until_held(&server, "/page.html");
        told.set_read_timeout(Some(std::time::Duration::from_millis(200)))
            .unwrap();
        told.read(&mut [0u8; 1]).unwrap_err();
        let _held = ask("/held-once/page.html", "one");
        told.set_read_timeout(Some(std::time::Duration::from_secs(10)))
            .unwrap();
        let mut reply = String::new();
        told.read_to_string(&mut reply).unwrap();
        assert!(reply.ends_with("page"), "{reply}");
        // One still waiting ends with the server.
        let mut never = ask("/when-held/page.html", "three");
        drop(server);
        let mut rest = Vec::new();
        assert!(!matches!(never.read_to_end(&mut rest), Ok(n) if n > 0));
    }

    #[test]
    fn a_browser_run_again_has_its_first_request_held_again() {
        let held = Held::default();
        for browser in ["Chrome/1", "QtWebEngine/6 Chrome/1"] {
            assert!(held.first(browser, "/a.html"));
            assert!(!held.first(browser, "/a.html"));
        }
        held.forget("QtWebEngine");
        assert!(held.first("QtWebEngine/6 Chrome/1", "/a.html"));
        assert!(!held.first("Chrome/1", "/a.html"), "it was not run again");
    }

    #[test]
    fn held_once_released_is_closed_at_once_and_left_to_no_one() {
        let held = Arc::new(Held::default());
        held.release();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (stream, _) = listener.accept().unwrap();
        held.hold(stream);
        assert!(
            held.threads
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .is_empty(),
            "a thread listed after release is never joined"
        );
        let mut rest = Vec::new();
        client.read_to_end(&mut rest).unwrap();
        assert!(rest.is_empty(), "closed with no answer");
    }

    #[test]
    fn loop_redirects_to_itself() {
        let server = WebServer::start().unwrap();
        let reply = get(&server, "/loop");
        assert!(reply.starts_with("HTTP/1.1 302 Found\r\n"), "{reply}");
        assert!(reply.contains("\r\nLocation: /loop\r\n"), "{reply}");
    }

    #[test]
    fn echo_answers_with_what_it_was_sent() {
        let server = WebServer::start().unwrap();
        let mut stream = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
        write!(
            stream,
            "PUT /echo HTTP/1.1\r\nHost: x\r\nX-Probe: yes\r\nContent-Length: 2\r\n\r\nhi"
        )
        .unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        assert!(
            reply.ends_with("\r\n\r\nPUT\nx-probe: yes\n\nhi"),
            "{reply}"
        );
    }
}
