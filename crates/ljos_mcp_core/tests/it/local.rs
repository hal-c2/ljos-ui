//! The in-process client against a surface that answers on the caller's
//! own thread, as the live inspector does.
#![cfg(feature = "client")]

use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use ljos_mcp_core::glue::RmcpServer;
use ljos_mcp_core::glue::local::{LocalClient, LocalError, LocalWake};
use ljos_mcp_core::{
    AppTools, CallCtx, Cap, CapSet, ErrorCode, McpSurface, NoArgs, ResourceContent, ResourceDef,
    ServerMeta, SurfaceError, ToolAnnotations, ToolDef, ToolFuture, ToolRegistry, ToolReply,
};
use rmcp::ServiceExt as _;
use rmcp::service::{MaybeSendFuture, NotificationContext};
use serde_json::{Value, json};
use tokio::sync::{Notify, oneshot};

type Ask = (String, oneshot::Sender<Result<ToolReply, SurfaceError>>);

/// Hands every call to whoever pumps, and wakes them.
struct Deferred {
    tools: ToolRegistry,
    asked: Arc<Mutex<Vec<Ask>>>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl McpSurface for Deferred {
    fn meta(&self) -> ServerMeta {
        ServerMeta {
            name: "deferred",
            version: "0",
            instructions: String::from("Ask and wait."),
        }
    }
    fn tools(&self) -> &ToolRegistry {
        &self.tools
    }
    fn resources(&self, _: &CallCtx) -> Vec<ResourceDef> {
        vec![ResourceDef {
            uri: "demo://notes".into(),
            name: "notes".into(),
            description: "Some notes.".into(),
            mime_type: "text/plain".into(),
        }]
    }
    fn read_resource(&self, uri: &str, _: &CallCtx) -> Result<Vec<ResourceContent>, SurfaceError> {
        match uri {
            "demo://notes" => Ok(vec![ResourceContent {
                uri: uri.to_string(),
                mime_type: "text/plain".into(),
                text: "a note".into(),
            }]),
            "demo://slow" => Err(SurfaceError::new(ErrorCode::Busy, "ask again")
                .with_details(serde_json::json!({ "queued": 16 }))),
            _ => Err(SurfaceError::not_found(format!("no resource `{uri}`"))),
        }
    }
    fn call_tool<'a>(&'a self, name: &'a str, ctx: &'a CallCtx, _: Value) -> ToolFuture<'a> {
        Box::pin(async move {
            self.tools.check(name, ctx)?;
            let (tx, rx) = oneshot::channel();
            self.asked.lock().unwrap().push((name.to_string(), tx));
            (self.wake)();
            rx.await.unwrap_or_else(|_| {
                Err(SurfaceError::new(ErrorCode::AppFaulted, "nobody answered"))
            })
        })
    }
}

fn rig(caps: CapSet) -> (LocalClient, Arc<Mutex<Vec<Ask>>>) {
    let wake = LocalWake::new();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let tools = ToolRegistry::new()
        .declare(
            ToolDef::new::<NoArgs>("look", "Looks.")
                .annotated(ToolAnnotations::READ_ONLY)
                .requires(Cap::Inspect),
        )
        .declare(ToolDef::new::<NoArgs>("picture", "Draws.").requires(Cap::Inspect))
        .declare(ToolDef::new::<NoArgs>("touch", "Touches.").requires(Cap::Input));
    let surface = Arc::new(Deferred {
        tools,
        asked: asked.clone(),
        wake: wake.hook(),
    });
    (LocalClient::connect(surface, caps, &wake).unwrap(), asked)
}

fn answer(asked: &Mutex<Vec<Ask>>) {
    for (name, reply) in asked.lock().unwrap().drain(..) {
        let out = match name.as_str() {
            "look" => Ok(ToolReply::from(json!({ "seen": 3 })).with_text("- window [e1]")),
            "picture" => Ok(ToolReply::from(json!({ "width": 1 }))
                .with_image("image/png", vec![0x89, b'P', b'N', b'G', 0, 255])),
            other => Err(SurfaceError::new(
                ErrorCode::Internal,
                format!("no `{other}`"),
            )),
        };
        let _ = reply.send(out);
    }
}

#[test]
fn the_caller_answers_its_own_call_when_it_is_woken() {
    let (mut client, asked) = rig(CapSet::of([Cap::Inspect]));
    assert_eq!(client.instructions().as_deref(), Some("Ask and wait."));
    let tools = client.tools().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["look", "picture"]);
    assert_eq!(tools[0].read_only, Some(true));
    assert_eq!(tools[0].description, "Looks.");

    let mut pumps = 0;
    let reply = client
        .call("look", json!({}), &mut || {
            pumps += 1;
            answer(&asked);
        })
        .unwrap();
    assert_eq!(pumps, 1, "one wake, one pump: nothing spins");
    assert!(!reply.is_error);
    assert_eq!(reply.structured, json!({ "seen": 3 }));
    assert_eq!(reply.text, "- window [e1]");
    assert_eq!(reply.error_code(), None);
}

#[test]
fn pictures_come_back_as_bytes() {
    let (mut client, asked) = rig(CapSet::of([Cap::Inspect]));
    let reply = client
        .call("picture", Value::Null, &mut || answer(&asked))
        .unwrap();
    assert_eq!(reply.images.len(), 1);
    assert_eq!(reply.images[0].mime, "image/png");
    assert_eq!(reply.images[0].data, [0x89, b'P', b'N', b'G', 0, 255]);
    assert_eq!(reply.structured, json!({ "width": 1 }));
}

#[test]
fn refusals_carry_their_code_and_never_reach_the_pump() {
    let (mut client, asked) = rig(CapSet::of([Cap::Inspect]));
    let mut pumped = false;
    let denied = client
        .call("touch", json!({}), &mut || pumped = true)
        .unwrap();
    assert!(denied.is_error);
    assert_eq!(denied.error_code(), Some("capability_denied"));
    assert!(
        denied.error_message().unwrap().contains("input"),
        "{denied:?}"
    );
    let unknown = client
        .call("fly", json!({}), &mut || pumped = true)
        .unwrap();
    assert_eq!(unknown.error_code(), Some("not_found"));
    assert!(!pumped);
    assert!(asked.lock().unwrap().is_empty());
    // Arguments that are not an object never leave the client.
    let e = client
        .call("look", json!([1]), &mut || pumped = true)
        .unwrap_err();
    assert!(
        matches!(e, LocalError::Refused(ref r) if r.code == ErrorCode::InvalidArgument),
        "{e}"
    );
}

#[test]
fn resources_are_listed_and_read() {
    let (mut client, _) = rig(CapSet::of([Cap::Inspect]));
    assert_eq!(client.resources().unwrap(), ["demo://notes"]);
    assert_eq!(
        client.read_resource("demo://notes", &mut || {}).unwrap(),
        "a note"
    );
    match client.read_resource("demo://secrets", &mut || {}) {
        Err(LocalError::Refused(r)) => assert_eq!(r.code, ErrorCode::NotFound),
        other => panic!("{other:?}"),
    }
    // A refusal the protocol has no number for keeps its code and details.
    match client.read_resource("demo://slow", &mut || {}) {
        Err(LocalError::Refused(r)) => {
            assert_eq!(r.code, ErrorCode::Busy);
            assert_eq!(r.message, "ask again");
            assert_eq!(r.details, Some(serde_json::json!({ "queued": 16 })));
        }
        other => panic!("{other:?}"),
    }
}

fn app_tool(name: &str) -> ToolDef {
    ToolDef::app(
        name.into(),
        "An application's.".into(),
        Default::default(),
        None,
    )
}

/// A surface that serves an application's tools beside its own.
fn app_rig(caps: CapSet) -> (LocalClient, Arc<AppTools>) {
    let wake = LocalWake::new();
    let app = Arc::new(AppTools::default());
    let surface = Arc::new(Deferred {
        tools: ToolRegistry::new().with_app(app.clone()),
        asked: Arc::new(Mutex::new(Vec::new())),
        wake: wake.hook(),
    });
    (LocalClient::connect(surface, caps, &wake).unwrap(), app)
}

/// Told over a pipe in this process, so it comes at once; the wait is for
/// a machine that is busy.
const TOLD: Duration = Duration::from_secs(10);

#[test]
fn a_client_is_told_when_the_applications_tools_change() {
    let (mut client, app) = app_rig(CapSet::of([Cap::App]));
    assert!(client.tells_tool_changes());
    assert!(client.tools().unwrap().is_empty());

    app.publish(vec![app_tool("save")]);
    assert!(client.told_tools_changed(TOLD));
    let names: Vec<String> = client
        .tools()
        .unwrap()
        .into_iter()
        .map(|t| t.name)
        .collect();
    assert_eq!(names, ["save"]);

    // The same tools again are no change, and nothing is told.
    app.publish(vec![app_tool("save")]);
    assert!(!client.told_tools_changed(Duration::from_millis(200)));

    app.publish(Vec::new());
    assert!(client.told_tools_changed(TOLD));
    assert!(client.tools().unwrap().is_empty());
}

/// A client that only listens for `notifications/tools/list_changed`.
#[derive(Clone, Default)]
struct Listening(Arc<Notify>);

impl rmcp::ClientHandler for Listening {
    fn on_tool_list_changed(
        &self,
        _context: NotificationContext<rmcp::RoleClient>,
    ) -> impl Future<Output = ()> + MaybeSendFuture + '_ {
        // `notify_one` keeps the news for a test that is not waiting yet.
        self.0.notify_one();
        std::future::ready(())
    }
}

#[test]
fn a_change_while_the_client_connects_is_told() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async {
        let wake = LocalWake::new();
        let app = Arc::new(AppTools::default());
        let surface = Arc::new(Deferred {
            tools: ToolRegistry::new().with_app(app.clone()),
            asked: Arc::new(Mutex::new(Vec::new())),
            wake: wake.hook(),
        });
        let (client_io, server_io) = tokio::io::duplex(64 * 1024);
        let mut serve = Box::pin(RmcpServer::new(surface, CapSet::of([Cap::App])).serve(server_io));
        // Run once: the server has started and waits for the client's
        // `initialize`.
        std::future::poll_fn(|cx| {
            assert!(serve.as_mut().poll(cx).is_pending());
            Poll::Ready(())
        })
        .await;
        app.publish(vec![app_tool("save")]);
        tokio::spawn(serve);
        let listening = Listening::default();
        let news = listening.0.clone();
        let _client = listening.serve(client_io).await.expect("client handshake");
        tokio::time::timeout(TOLD, news.notified())
            .await
            .expect("told of the tools published while it connected");
    });
}

#[test]
fn a_client_that_may_not_see_the_applications_tools_is_not_told_of_them() {
    let (mut client, app) = app_rig(CapSet::of([Cap::Inspect]));
    assert!(!client.tells_tool_changes());
    app.publish(vec![app_tool("save")]);
    assert!(!client.told_tools_changed(Duration::from_millis(200)));
}
