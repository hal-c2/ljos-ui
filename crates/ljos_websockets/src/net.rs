//! The connections themselves, off the Engine thread.
//!
//! Every connection of the process is a task on one tokio runtime with
//! one thread, made the first time a socket opens. That thread sleeps in
//! the kernel until a socket has news or the Engine thread has something
//! to send, so an idle connection costs no CPU. What arrives goes to the
//! Engine thread through its inbox ([`UiHandle::send_async`]): a socket
//! that talks faster than the application reads waits for room, and the
//! peer feels it as TCP back-pressure, so nothing piles up unbounded.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use futures::{SinkExt, StreamExt};
use ljos_engine::Engine;
use ljos_platform::Job;
use ljos_runtime::UiHandle;
use rustls::pki_types::ServerName;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{self, Message};

/// How long a socket closed by the application waits for the server's
/// answering close frame before it lets the connection go.
const CLOSE_WAIT: Duration = Duration::from_secs(2);

/// What the Engine thread hands a connection.
pub(crate) enum Out {
    Text(String),
    Binary(Vec<u8>),
}

/// What a connection tells the Engine thread.
pub(crate) enum Event {
    Opened,
    Text(String),
    Binary(Vec<u8>),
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
    pub out: mpsc::UnboundedSender<Out>,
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

/// Opens a connection to `url` (ws:// or wss://), whose news `deliver`
/// gets on the Engine thread `inbox` belongs to.
pub(crate) fn connect(url: String, inbox: UiHandle<Job>, deliver: Deliver) -> Connection {
    let (out, rx) = mpsc::unbounded_channel();
    let task = runtime().spawn(async move {
        let end = run(&url, rx, &inbox, &deliver)
            .await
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

type Ws<S> = tokio_tungstenite::WebSocketStream<S>;

/// Opens the connection and carries it until it ends: how it ended, or
/// why it never opened.
async fn run(
    url: &str,
    rx: mpsc::UnboundedReceiver<Out>,
    inbox: &UiHandle<Job>,
    deliver: &Deliver,
) -> Result<Event, String> {
    let request = url.into_client_request().map_err(|e| e.to_string())?;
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
    if !secure {
        let (ws, _) = tokio_tungstenite::client_async(request, tcp)
            .await
            .map_err(handshake_error)?;
        tell(inbox, deliver, Event::Opened).await;
        return Ok(pump(ws, rx, inbox, deliver).await);
    }
    let name = ServerName::try_from(host).map_err(|e| e.to_string())?;
    let tls = tls().connect(name, tcp).await.map_err(|e| e.to_string())?;
    let (ws, _) = tokio_tungstenite::client_async(request, tls)
        .await
        .map_err(handshake_error)?;
    tell(inbox, deliver, Event::Opened).await;
    Ok(pump(ws, rx, inbox, deliver).await)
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

/// TLS as a browser checks it: the webpki roots, on ring, the provider
/// named here so that whatever else links rustls with another changes
/// nothing.
fn tls() -> tokio_rustls::TlsConnector {
    static CONFIG: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
    let config = CONFIG.get_or_init(|| {
        let roots = rustls::RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        };
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        Arc::new(
            rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .expect("ring speaks TLS 1.2 and 1.3")
                .with_root_certificates(roots)
                .with_no_client_auth(),
        )
    });
    tokio_rustls::TlsConnector::from(Arc::clone(config))
}

/// Carries messages both ways until one end closes; what ended it.
async fn pump<S>(
    ws: Ws<S>,
    mut rx: mpsc::UnboundedReceiver<Out>,
    inbox: &UiHandle<Job>,
    deliver: &Deliver,
) -> Event
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (mut sink, mut stream) = ws.split();
    loop {
        tokio::select! {
            out = rx.recv() => {
                let sent = match out {
                    Some(Out::Text(t)) => sink.send(Message::text(t)).await,
                    Some(Out::Binary(b)) => sink.send(Message::binary(b)).await,
                    None => break,
                };
                if let Err(e) = sent {
                    return ended(e);
                }
            }
            got = stream.next() => match got {
                Some(Ok(Message::Text(t))) => {
                    tell(inbox, deliver, Event::Text(t.as_str().to_owned())).await;
                }
                Some(Ok(Message::Binary(b))) => {
                    tell(inbox, deliver, Event::Binary(b.to_vec())).await;
                }
                // tungstenite answers pings and the server's close itself.
                Some(Ok(Message::Close(_))) | None => return Event::Closed,
                Some(Ok(_)) => {}
                Some(Err(e)) => return ended(e),
            }
        }
    }
    // The application closed it: a close frame, then the server's answer,
    // for as long as a server may reasonably take.
    let _ = sink.send(Message::Close(None)).await;
    let _ = tokio::time::timeout(CLOSE_WAIT, async {
        while let Some(Ok(_)) = stream.next().await {}
    })
    .await;
    Event::Closed
}

fn ended(e: tungstenite::Error) -> Event {
    match e {
        tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed => Event::Closed,
        e => Event::Failed(e.to_string()),
    }
}
