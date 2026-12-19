//! An MCP client of an inspector in another process: `initialize` once,
//! then tools called and listed, each call one `POST`.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value as Json, json};

use super::token::{Target, TokenError, Trust, read_token_file, token_file_of};
use super::wire::{self, Answer};
use crate::ErrorCode;
use crate::protocol::{self, BadImage, Refusal, ToolResult};

/// How long a call may take beyond the wait it asks for.
pub const PATIENCE: Duration = Duration::from_secs(30);

/// The longest wait a call may ask for: `app_watch`'s own limit.
const LONGEST_WAIT: Duration = Duration::from_secs(3600);

/// Why a call gave no result.
#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    /// The token file was not read or not believed.
    #[error(transparent)]
    Token(#[from] TokenError),
    /// The inspector could not be asked at all.
    #[error(transparent)]
    Unreached(#[from] wire::Unreached),
    /// Turned away for asking too often, before anything ran.
    #[error("rate_limited: {body}")]
    RateLimited {
        retry_after: Option<Duration>,
        body: String,
    },
    /// Answered with an HTTP status that is not success.
    #[error("the inspector answered {status}: {body}")]
    Status { status: u16, body: String },
    /// An answer that is not what the protocol says one is.
    #[error("the inspector's answer is not a JSON-RPC answer: {0}")]
    BadAnswer(String),
    /// Refused by the protocol rather than by a tool: an unknown tool or
    /// method, arguments that do not fit.
    #[error("{message} ({code})")]
    Protocol {
        code: i64,
        message: String,
        data: Option<Json>,
    },
    /// The tool ran and refused (`isError`), with its code and details.
    #[error("{}: {message}", code.as_deref().unwrap_or("error"))]
    Tool {
        /// The word the tool gave (`stale_ref`, `capability_denied`, …).
        code: Option<String>,
        message: String,
        details: Option<Json>,
        /// Everything the refusal carried; boxed, as it is seldom read.
        result: Box<ToolResult>,
    },
}

impl ToolError {
    /// The refusal's code as this crate knows it; the word itself is in
    /// [`ToolError::Tool`] for codes this crate does not know.
    pub fn code(&self) -> Option<ErrorCode> {
        match self {
            ToolError::Tool { code, .. } => code.as_deref().and_then(ErrorCode::of),
            ToolError::Protocol { data, .. } => data
                .as_ref()
                .and_then(|d| d["code"].as_str())
                .and_then(ErrorCode::of),
            ToolError::RateLimited { .. } => Some(ErrorCode::Busy),
            _ => None,
        }
    }

    /// The refusal's details, when it gave any.
    pub fn details(&self) -> Option<&Json> {
        match self {
            ToolError::Tool { details, .. } => details.as_ref(),
            ToolError::Protocol { data, .. } => data.as_ref().and_then(|d| d.get("details")),
            _ => None,
        }
    }
}

impl From<BadImage> for ToolError {
    fn from(bad: BadImage) -> ToolError {
        ToolError::BadAnswer(bad.to_string())
    }
}

/// Where the inspector is named.
#[derive(Debug, Clone)]
enum Source {
    /// Given once.
    Target(Target),
    /// Read again for every call, so an application started again, with
    /// a new port and token, is reached again.
    File { path: PathBuf, trust: Trust },
}

/// A client of one inspector. Every call is its own `POST` with no
/// connection kept, so a client nobody calls costs nothing.
#[derive(Debug)]
pub struct Client {
    source: Source,
    name: String,
    version: String,
    next_id: AtomicU64,
    server: tokio::sync::OnceCell<Json>,
    /// The tools that ask their person, as last listed.
    consents: protocol::ConsentWaits,
}

impl Client {
    fn of(source: Source) -> Client {
        Client {
            source,
            name: env!("CARGO_PKG_NAME").to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            next_id: AtomicU64::new(1),
            server: tokio::sync::OnceCell::new(),
            consents: protocol::ConsentWaits::default(),
        }
    }

    /// A client of the inspector `target` names.
    pub fn new(target: Target) -> Client {
        Client::of(Source::Target(target))
    }

    /// A client of the inspector `path` names, believed as far as `trust`
    /// says. The file is read now, to say at once what is wrong with it,
    /// and again for every call.
    pub fn from_token_file(path: impl Into<PathBuf>, trust: Trust) -> Result<Client, TokenError> {
        let path = path.into();
        read_token_file(&path, trust)?;
        Ok(Client::of(Source::File { path, trust }))
    }

    /// A client of the inspector process `pid` serves, by the token file
    /// it wrote in `dir` or its `target/ljos`. For one just started, wait
    /// for the file first with [`super::wait_for_token`].
    pub fn for_pid(dir: &Path, pid: u32) -> Result<Client, TokenError> {
        Client::from_token_file(token_file_of(dir, pid)?, Trust::FOUND)
    }

    /// The name and version told to the inspector, which it shows in its
    /// log beside what this client asks.
    #[must_use]
    pub fn with_client_info(mut self, name: impl Into<String>, version: impl Into<String>) -> Self {
        self.name = name.into();
        self.version = version.into();
        self
    }

    /// The inspector as its token file says now.
    pub fn target(&self) -> Result<Target, TokenError> {
        match &self.source {
            Source::Target(target) => Ok(target.clone()),
            Source::File { path, trust } => read_token_file(path, *trust),
        }
    }

    /// The calls a second the inspector answers this client, as its token
    /// file says now, for a caller to budget its calls by. An inspector
    /// whose file states none answers the default.
    pub fn calls_per_second(&self) -> Result<u32, TokenError> {
        Ok(self
            .target()?
            .calls_per_second
            .unwrap_or(crate::DEFAULT_CALLS_PER_SECOND))
    }

    /// The MCP handshake, made once: the inspector's `initialize` result
    /// (its name, version, capabilities and instructions). The calls below
    /// make it themselves when it has not been made.
    pub async fn initialize(&self) -> Result<&Json, ToolError> {
        self.server
            .get_or_try_init(|| async {
                let params = protocol::initialize_params(&self.name, &self.version);
                let server = self.request("initialize", params, PATIENCE).await?;
                self.notify("notifications/initialized").await?;
                Ok(server)
            })
            .await
    }

    /// Calls the tool `name` with `args` (a JSON object). A call that asks
    /// to wait (`wait_ms`) is given that long beyond [`PATIENCE`], and one
    /// of a tool listed as asking its application's person is given as long
    /// as the person has to answer: the tools are listed before each call
    /// of any but the inspector's own, which never ask.
    pub async fn call_tool(&self, name: &str, args: Json) -> Result<ToolResult, ToolError> {
        self.initialize().await?;
        // The tools are listed by the inspector that is called: one started
        // again in between offers its own.
        let target = self.target()?;
        self.consents.reach(&target.url, &target.token);
        if !self.consents.settled(name) {
            // A listing that fails leaves the call timed as one that does
            // not ask.
            let _ = list_tools(&target, &self.next_id, &self.consents).await;
        }
        let wait = args["wait_ms"]
            .as_u64()
            .map_or(Duration::ZERO, Duration::from_millis)
            .min(LONGEST_WAIT);
        let params = protocol::tool_call_params(name, &args);
        let limit = wait + self.consents.of(name) + PATIENCE;
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let result = rpc(&target, id, "tools/call", params, limit).await?;
        if result["isError"] == json!(true) {
            let refusal = Refusal::of(&result)?;
            return Err(ToolError::Tool {
                code: refusal.code,
                message: refusal.message,
                details: refusal.details,
                result: Box::new(refusal.result),
            });
        }
        Ok(ToolResult::of(&result)?)
    }

    /// Every tool the inspector offers this client, as `tools/list` gives
    /// each: its name, description and schemas.
    pub async fn list_tools(&self) -> Result<Vec<Json>, ToolError> {
        self.initialize().await?;
        let target = self.target()?;
        self.consents.reach(&target.url, &target.token);
        list_tools(&target, &self.next_id, &self.consents).await
    }

    /// One JSON-RPC request, answered within `limit`: its `result`.
    pub async fn request(
        &self,
        method: &str,
        params: Json,
        limit: Duration,
    ) -> Result<Json, ToolError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        rpc(&self.target()?, id, method, params, limit).await
    }

    async fn notify(&self, method: &str) -> Result<(), ToolError> {
        let body = protocol::notification(method);
        let answer = wire::post(&self.target()?, body.to_string(), PATIENCE).await?;
        status(&answer)
    }

    /// This client for synchronous code.
    pub fn blocking(self) -> BlockingClient {
        BlockingClient(Arc::new(self))
    }
}

/// Learns from `target`'s `tools/list` how long a call of each tool that
/// asks its application's person may wait for them, for a client that
/// times calls it does not make itself (`ljos attach` relays an agent's):
/// an inspector answers each request on its own, so this needs no session.
/// What another inspector listed is forgotten.
pub async fn learn_consents(
    target: &Target,
    consents: &protocol::ConsentWaits,
) -> Result<(), ToolError> {
    consents.reach(&target.url, &target.token);
    list_tools(target, &AtomicU64::new(1), consents)
        .await
        .map(drop)
}

/// Every page of `target`'s `tools/list`, each learned from by `consents`.
async fn list_tools(
    target: &Target,
    next_id: &AtomicU64,
    consents: &protocol::ConsentWaits,
) -> Result<Vec<Json>, ToolError> {
    let mut tools = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let params = protocol::tool_list_params(cursor.as_deref());
        let id = next_id.fetch_add(1, Ordering::Relaxed);
        let page = rpc(target, id, "tools/list", params, PATIENCE).await?;
        consents.learn(&page);
        tools.extend(page["tools"].as_array().into_iter().flatten().cloned());
        match page["nextCursor"].as_str() {
            // A cursor given twice would page forever.
            Some(next) if cursor.as_deref() != Some(next) => cursor = Some(next.to_owned()),
            _ => return Ok(tools),
        }
    }
}

/// JSON-RPC request `id` to `target`, answered within `limit`: its `result`.
async fn rpc(
    target: &Target,
    id: u64,
    method: &str,
    params: Json,
    limit: Duration,
) -> Result<Json, ToolError> {
    let body = protocol::request(id, method, &params);
    let answer = wire::post(target, body.to_string(), limit).await?;
    let mut reply = read_reply(&answer, id)?;
    if let Some(error) = reply.get_mut("error") {
        return Err(ToolError::Protocol {
            code: error["code"].as_i64().unwrap_or(0),
            message: error["message"].as_str().unwrap_or("refused").to_owned(),
            data: error.get_mut("data").map(Json::take),
        });
    }
    match reply.get_mut("result") {
        Some(result) => Ok(result.take()),
        None => Err(ToolError::BadAnswer(format!(
            "the answer to {method} has neither a result nor an error"
        ))),
    }
}

fn status(answer: &Answer) -> Result<(), ToolError> {
    let body = || String::from_utf8_lossy(&answer.body).trim().to_owned();
    match answer.status {
        200..=299 => Ok(()),
        429 => Err(ToolError::RateLimited {
            retry_after: answer.retry_after,
            body: body(),
        }),
        status => Err(ToolError::Status {
            status,
            body: body(),
        }),
    }
}

/// The message of `answer` that answers request `id`.
fn read_reply(answer: &Answer, id: u64) -> Result<Json, ToolError> {
    status(answer)?;
    for message in answer.messages() {
        let message: Json = serde_json::from_str(message)
            .map_err(|e| ToolError::BadAnswer(format!("not JSON: {e}")))?;
        if message["id"] == json!(id) {
            return Ok(message);
        }
    }
    Err(ToolError::BadAnswer(format!("no answer to request {id}")))
}

/// A [`Client`] for synchronous code. Each call runs on the process's one
/// client thread ([`super::spawn`]), on a runtime of its own, and the
/// caller waits for its answer: so it may be called from a thread of any
/// runtime, which is neither entered nor blocked on, and from code with
/// none. A call waits no longer than the client's own limits.
#[derive(Debug, Clone)]
pub struct BlockingClient(Arc<Client>);

impl BlockingClient {
    pub fn new(client: Client) -> BlockingClient {
        client.blocking()
    }

    /// The async client this one runs.
    pub fn client(&self) -> &Arc<Client> {
        &self.0
    }

    fn run<T, F>(&self, call: impl FnOnce(Arc<Client>) -> F) -> Result<T, ToolError>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, ToolError>> + Send + 'static,
    {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let job = call(Arc::clone(&self.0));
        wire::spawn(async move {
            let _ = tx.send(job.await);
        })?;
        rx.recv().unwrap_or_else(|_| {
            Err(ToolError::Unreached(wire::Unreached(
                "the client thread has ended".to_owned(),
            )))
        })
    }

    /// [`Client::initialize`].
    pub fn initialize(&self) -> Result<Json, ToolError> {
        self.run(|c| async move { c.initialize().await.cloned() })
    }

    /// [`Client::call_tool`].
    pub fn call_tool(&self, name: &str, args: Json) -> Result<ToolResult, ToolError> {
        let name = name.to_owned();
        self.run(|c| async move { c.call_tool(&name, args).await })
    }

    /// [`Client::list_tools`].
    pub fn list_tools(&self) -> Result<Vec<Json>, ToolError> {
        self.run(|c| async move { c.list_tools().await })
    }

    /// [`Client::request`].
    pub fn request(&self, method: &str, params: Json, limit: Duration) -> Result<Json, ToolError> {
        let method = method.to_owned();
        self.run(move |c| async move { c.request(&method, params, limit).await })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use serde_json::{Value as Json, json};

    use super::Client;
    use crate::glue::http::{HttpConfig, HttpServer};
    use crate::remote::Target;
    use crate::{
        AppTools, CallCtx, Cap, CapSet, McpSurface, ServerMeta, ToolDef, ToolFuture, ToolRegistry,
        ToolReply, typed,
    };

    /// An inspector with a tool that asks its person, who has two minutes,
    /// and one that does not; and an application's `post`.
    struct Asking(ToolRegistry);

    impl McpSurface for Asking {
        fn meta(&self) -> ServerMeta {
            ServerMeta {
                name: "asking",
                version: "1",
                instructions: String::new(),
            }
        }
        fn tools(&self) -> &ToolRegistry {
            &self.0
        }
        fn call_tool<'a>(&'a self, name: &'a str, ctx: &'a CallCtx, args: Json) -> ToolFuture<'a> {
            Box::pin(async move {
                if name == "post" {
                    return Ok(ToolReply::from(json!({ "posted": true })));
                }
                let (v, _) = self.0.call(name, ctx, args);
                Ok(ToolReply::from(v?))
            })
        }
    }

    fn post(asks: Option<Duration>) -> ToolDef {
        let input = json!({ "type": "object" }).as_object().cloned().unwrap();
        let def = ToolDef::app("post".into(), "Posts.".into(), input, None);
        match asks {
            Some(wait) => def.asking(wait),
            None => def,
        }
    }

    // A tool that asks is waited for as long as its person has to answer
    // on its first call, made before the client listed the tools: the
    // client lists them first. The inspector's own tools are not listed
    // for again; the application's are, before each call, as one may come
    // to ask while it runs.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_tool_that_asks_is_waited_for_on_its_first_call_and_once_it_comes_to() {
        let app = Arc::new(AppTools::new());
        app.publish(vec![post(None)]);
        let surface = Arc::new(Asking(
            ToolRegistry::new()
                .with_app(app.clone())
                .with(
                    ToolDef::new::<Json>("send", "Sends, once allowed.")
                        .asking(Duration::from_secs(120)),
                    typed(|_, _: Json| Ok(json!({ "sent": true }))),
                )
                .with(
                    ToolDef::new::<Json>("count", "Counts."),
                    typed(|_, _: Json| Ok(json!({ "count": 1 }))),
                ),
        ));
        let caps = CapSet::of([Cap::Inspect, Cap::App]);
        let mut server = HttpServer::start(surface, HttpConfig::loopback(caps)).unwrap();
        let client = Client::new(Target {
            url: server.url().to_owned(),
            token: server.token().as_str().to_owned(),
            pid: None,
            calls_per_second: None,
        });
        assert!(!client.consents.settled("send"));
        let sent = client.call_tool("send", json!({})).await.unwrap();
        assert_eq!(sent.structured, json!({ "sent": true }));
        assert_eq!(client.consents.of("send"), Duration::from_secs(120));
        assert!(client.consents.settled("count"));
        assert!(client.call_tool("gone", json!({})).await.is_err());
        assert!(!client.consents.settled("gone"));
        assert_eq!(client.consents.of("gone"), Duration::ZERO);

        let posted = client.call_tool("post", json!({})).await.unwrap();
        assert_eq!(posted.structured, json!({ "posted": true }));
        assert!(!client.consents.settled("post"));
        assert_eq!(client.consents.of("post"), Duration::ZERO);
        // The application makes `post` ask: its next call is timed so.
        app.publish(vec![post(Some(Duration::from_secs(90)))]);
        client.call_tool("post", json!({})).await.unwrap();
        assert_eq!(client.consents.of("post"), Duration::from_secs(90));
        server.stop().unwrap();
    }
}
