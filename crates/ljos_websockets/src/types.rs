//! `WebSocket` (QtWebSockets): a client connection to a WebSocket server.

use ljos_engine::{
    Atom, ConvertError, Cx, EngineError, LjosObject, LjosValue, PropIndex, QtObject, TypeTag, Url,
    Value, ljos_impl,
};

use crate::driver;

/// The keys of `WebSocket.Status`, in Qt's order.
pub(crate) mod status {
    pub const CONNECTING: i32 = 0;
    pub const OPEN: i32 = 1;
    pub const CLOSING: i32 = 2;
    pub const CLOSED: i32 = 3;
    pub const ERROR: i32 = 4;
}

fn enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![(
        "Status",
        vec![
            ("Connecting", i64::from(status::CONNECTING)),
            ("Open", i64::from(status::OPEN)),
            ("Closing", i64::from(status::CLOSING)),
            ("Closed", i64::from(status::CLOSED)),
            ("Error", i64::from(status::ERROR)),
        ],
    )]
}

/// `requestedSubprotocols`, a `list<string>` as Qt's table says: one
/// value given is the list of it, made text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Subprotocols(pub Vec<String>);

impl LjosValue for Subprotocols {
    fn type_tag() -> TypeTag {
        TypeTag::List(Some(Atom::intern("string")))
    }
    fn to_value(&self) -> Value {
        self.0.to_value()
    }
    fn from_value(v: &Value) -> Result<Self, ConvertError> {
        Vec::<String>::from_value(v).map(Subprotocols)
    }
}

/// `WebSocket` (QtWebSockets): while `active` and the application is
/// started (Ljos.Lifecycle), connected to `url`. Hidden, the application
/// closes it; shown again, it opens a new connection to the same `url`.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtWebSockets",
    name = "WebSocket",
    extends = QtObject,
    enums = enums
)]
pub struct WebSocket {
    #[ljos(base)]
    pub object: QtObject,
    /// `ws://` or `wss://`. A new one, while active, closes the old
    /// connection and opens one to it.
    #[ljos(notify, change = Self::follow)]
    pub url: Url,
    #[ljos(notify, change = Self::follow)]
    pub active: bool,
    /// Asked of the server as the socket opens, the one most wanted
    /// first. Qt 6.11: a new list waits for the next opening; an open
    /// connection is kept.
    #[ljos(notify)]
    pub requested_subprotocols: Subprotocols,
    /// The one of them the server chose, while the socket is open; empty
    /// when it chose none.
    #[ljos(notify, readonly)]
    pub negotiated_subprotocol: String,
    #[ljos(notify, readonly, enumeration = "Status")]
    pub status: i32,
    /// What went wrong last, said for a person; empty from a new
    /// connection on until something does.
    #[ljos(notify, readonly)]
    pub error_string: String,
}

impl Default for WebSocket {
    fn default() -> Self {
        WebSocket {
            object: QtObject::default(),
            url: Url::default(),
            active: false,
            requested_subprotocols: Subprotocols::default(),
            negotiated_subprotocol: String::new(),
            status: status::CLOSED,
            // Qt 6.11: what a socket that never opened says.
            error_string: "QQmlWebSocket is not ready.".to_owned(),
        }
    }
}

#[ljos_impl]
impl WebSocket {
    #[ljos(signal, name = "textMessageReceived")]
    fn text_message_received(message: String);
    /// `message` is an ArrayBuffer.
    #[ljos(signal, name = "binaryMessageReceived")]
    fn binary_message_received(message: Value);
    /// The answer to a ping: `elapsed_time` milliseconds after it, with
    /// its payload (an ArrayBuffer).
    #[ljos(signal)]
    fn pong(elapsed_time: f64, payload: Value);

    /// Sends `message` as one text frame: its length in bytes (UTF-8), or
    /// 0 when the socket is not open, which is then an error.
    #[ljos(invokable, name = "sendTextMessage")]
    fn send_text_message(cx: &Cx, message: String) -> f64 {
        driver::send_text(cx.engine, cx.this, message)
    }

    /// Sends `message` (an ArrayBuffer, a typed array or a view of one)
    /// as one binary frame: its length in bytes, or 0 when the socket is
    /// not open, which is then an error. Qt 6.11: a string is sent as its
    /// UTF-8; anything else that is not bytes is not sent, returns 0 and
    /// leaves the socket as it is.
    #[ljos(invokable, name = "sendBinaryMessage")]
    fn send_binary_message(cx: &Cx, message: Value) -> f64 {
        let bytes = match (cx.engine.js_bytes(&message), &message) {
            (Some(bytes), _) => bytes,
            (None, Value::String(text)) => text.to_string().into_bytes(),
            (None, _) => return 0.0,
        };
        driver::send_binary(cx.engine, cx.this, bytes)
    }

    /// Pings the server with `payload` (an ArrayBuffer, a typed array or
    /// a view of one; empty when there is none), at most 125 bytes of it
    /// (RFC 6455 §5.5): the server's `pong` says how long it took. A socket
    /// that is not open has an error instead.
    #[ljos(invokable)]
    fn ping(cx: &Cx, payload: Value) {
        let mut bytes = cx.engine.js_bytes(&payload).unwrap_or_default();
        bytes.truncate(125);
        driver::ping(cx.engine, cx.this, bytes);
    }

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        driver::completed(cx.engine, cx.this);
        Ok(())
    }
}

impl WebSocket {
    /// `url` or `active` changed: connect, reconnect or close to match.
    fn follow(cx: &Cx, _: PropIndex) {
        driver::follow(cx.engine, cx.this);
    }
}
