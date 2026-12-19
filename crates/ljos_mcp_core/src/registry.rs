use std::{
    borrow::Cow,
    collections::HashSet,
    sync::{
        Arc, RwLock,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

use crate::{
    CapSet, DEFAULT_RESULT_BYTES, ErrorCode, HARD_RESULT_BYTES, SurfaceError, caps::Cap,
    size::cap_result,
};

/// Descriptions stay short so a tool list costs few tokens (§19.6).
const MAX_DESCRIPTION_CHARS: usize = 300;

/// Hints only (§19.7): the server enforces [`Cap`]s, clients may not trust these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ToolAnnotations {
    pub read_only: bool,
    pub destructive: bool,
    pub idempotent: bool,
    pub open_world: bool,
}

impl ToolAnnotations {
    /// Pure analysis: reads, never writes, repeatable, closed world.
    pub const READ_ONLY: Self = Self {
        read_only: true,
        destructive: false,
        idempotent: true,
        open_world: false,
    };
    /// Writes, but additively and repeatably.
    pub const WRITE: Self = Self {
        read_only: false,
        destructive: false,
        idempotent: true,
        open_world: false,
    };
}

/// Empty argument object for tools that take none.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoArgs {}

#[derive(Clone, Debug)]
pub struct ToolDef {
    /// Static for the tools a server is built with; owned for the ones an
    /// application declares while it runs ([`AppTools`]).
    pub name: Cow<'static, str>,
    pub description: Cow<'static, str>,
    pub input_schema: Arc<Map<String, Value>>,
    pub output_schema: Option<Arc<Map<String, Value>>>,
    /// `None` means any client may call it.
    pub required_cap: Option<Cap>,
    pub annotations: ToolAnnotations,
    /// Per-tool budget for the whole response; clamped to
    /// [`crate::HARD_RESULT_BYTES`]. The glue sends the structured value twice
    /// (as `structuredContent` and as a text mirror), so each copy gets half.
    pub max_result_bytes: usize,
    /// How long a call may wait for its application's person to allow it
    /// before it runs: nothing for an application's tool that does not ask,
    /// `None` for a tool that never does (the inspector's own). Listed in
    /// the tool's `_meta` ([`crate::protocol::CONSENT_META`]), so a client
    /// gives a call of it that much longer than any other's, and lists an
    /// application's tools again before it calls one, as the application
    /// may make it ask while it runs.
    pub consent: Option<Duration>,
}

fn schema_object<T: JsonSchema>() -> Arc<Map<String, Value>> {
    let Value::Object(mut map) = schemars::schema_for!(T).to_value() else {
        unreachable!("a schemars root schema is always an object")
    };
    // The meta-schema URI adds tokens and no information for clients.
    map.remove("$schema");
    Arc::new(map)
}

impl ToolDef {
    /// Whether a client is offered `other` as it is offered this: the
    /// same name, words, schemas, hints and right.
    pub fn offered_as(&self, other: &ToolDef) -> bool {
        self.name == other.name
            && self.description == other.description
            && self.input_schema == other.input_schema
            && self.output_schema == other.output_schema
            && self.required_cap == other.required_cap
            && self.annotations == other.annotations
            && self.consent == other.consent
    }

    /// `I` is the argument type; its schema becomes `inputSchema`.
    ///
    /// # Panics
    /// If `description` exceeds 300 characters: that is a programming error
    /// caught by the first test run, not a runtime condition.
    pub fn new<I: JsonSchema>(name: &'static str, description: &'static str) -> Self {
        assert!(
            description.chars().count() <= MAX_DESCRIPTION_CHARS,
            "tool `{name}` description exceeds {MAX_DESCRIPTION_CHARS} characters"
        );
        Self {
            name: Cow::Borrowed(name),
            description: Cow::Borrowed(description),
            input_schema: schema_object::<I>(),
            output_schema: None,
            required_cap: None,
            annotations: ToolAnnotations::READ_ONLY,
            max_result_bytes: DEFAULT_RESULT_BYTES,
            consent: None,
        }
    }

    /// A tool an application declares (`Ljos.Mcp`'s `McpTool`): its schemas
    /// come from the application, it needs [`Cap::App`], and it may change
    /// what the application holds, so it is not marked read-only. It is
    /// listed as asking its person for nothing until it is made to
    /// ([`asking`](Self::asking)).
    ///
    /// A description longer than 300 characters is cut there, with an
    /// ellipsis: it is the application's text, not a bug in this program.
    pub fn app(
        name: String,
        description: String,
        input_schema: Map<String, Value>,
        output_schema: Option<Map<String, Value>>,
    ) -> Self {
        let description = match description.char_indices().nth(MAX_DESCRIPTION_CHARS - 1) {
            Some((at, _)) => format!("{}…", &description[..at]),
            None => description,
        };
        Self {
            name: Cow::Owned(name),
            description: Cow::Owned(description),
            input_schema: Arc::new(input_schema),
            output_schema: output_schema.map(Arc::new),
            required_cap: Some(Cap::App),
            annotations: ToolAnnotations {
                read_only: false,
                destructive: false,
                idempotent: false,
                open_world: false,
            },
            max_result_bytes: DEFAULT_RESULT_BYTES,
            consent: Some(Duration::ZERO),
        }
    }

    /// A tool whose calls wait for its application's person, who has up to
    /// `wait` to allow each.
    #[must_use]
    pub fn asking(mut self, wait: Duration) -> Self {
        self.consent = Some(wait);
        self
    }

    #[must_use]
    pub fn output<O: JsonSchema>(mut self) -> Self {
        self.output_schema = Some(schema_object::<O>());
        self
    }

    #[must_use]
    pub fn requires(mut self, cap: Cap) -> Self {
        self.required_cap = Some(cap);
        self
    }

    #[must_use]
    pub fn annotated(mut self, annotations: ToolAnnotations) -> Self {
        self.annotations = annotations;
        self
    }

    #[must_use]
    pub fn max_result_bytes(mut self, bytes: usize) -> Self {
        self.max_result_bytes = bytes;
        self
    }

    /// The budget of one copy of the answer: the model's text and the
    /// structured value each get half of the tool's budget.
    pub fn per_copy_bytes(&self) -> usize {
        self.max_result_bytes.min(HARD_RESULT_BYTES) / 2
    }
}

/// Per-call context: who is calling and with which rights.
#[derive(Clone, Debug)]
pub struct CallCtx {
    pub caps: CapSet,
    /// The name the client gave itself: in the request's `_meta`
    /// (`io.modelcontextprotocol/clientInfo`), else when it connected.
    pub client: Option<String>,
    /// Which connection the call came in on. Two clients may give the same
    /// name, so a surface that must tell writers apart (to keep one's edit
    /// from being taken for another's) uses this, never `client`.
    pub connection: ConnectionId,
}

impl CallCtx {
    /// A call from a client that gave no name, on a connection of its own.
    pub fn new(caps: CapSet) -> Self {
        CallCtx {
            caps,
            client: None,
            connection: ConnectionId::next(),
        }
    }
}

/// Names one connection for as long as the process runs. Ids are handed out
/// from a counter, so none repeats and none is derived from anything a client
/// said; they mean nothing across processes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ConnectionId(u64);

impl ConnectionId {
    /// A fresh id, different from every one handed out before.
    pub fn next() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        ConnectionId(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }

    /// The number, for a log line or a map key a surface keeps outside Rust.
    pub fn get(self) -> u64 {
        self.0
    }
}

/// A tool's result before capping. `Ok` values are JSON objects (anything
/// else is wrapped as `{"value": …}`).
pub type ToolOutput = Result<Value, SurfaceError>;
pub type ToolHandler = Arc<dyn Fn(&CallCtx, Value) -> ToolOutput + Send + Sync>;

/// Adapts a typed function into a [`ToolHandler`]: arguments are deserialised
/// (failures become `invalid_argument`) and the output serialised.
pub fn typed<I, O, F>(f: F) -> ToolHandler
where
    I: DeserializeOwned,
    O: Serialize,
    F: Fn(&CallCtx, I) -> Result<O, SurfaceError> + Send + Sync + 'static,
{
    Arc::new(move |ctx, args| {
        // Clients may omit `arguments` for a no-arg tool.
        let args = if args.is_null() {
            Value::Object(Map::new())
        } else {
            args
        };
        let input: I = serde_json::from_value(args)
            .map_err(|e| SurfaceError::invalid_argument(e.to_string()))?;
        let out = f(ctx, input)?;
        serde_json::to_value(out).map_err(|e| SurfaceError::new(ErrorCode::Internal, e.to_string()))
    })
}

/// The refusal for a tool the caller has no right to: it names the missing
/// capability, so the reader knows what to ask the person at the keyboard for.
pub fn denied(name: &str, cap: Cap, ctx: &CallCtx) -> SurfaceError {
    SurfaceError::new(
        ErrorCode::CapabilityDenied,
        format!("tool `{name}` needs the `{cap}` capability"),
    )
    .with_details(serde_json::json!({ "required": cap, "granted": ctx.caps }))
}

#[derive(Debug, thiserror::Error)]
pub enum ToolRegistryError {
    #[error("tool `{0}` registered twice")]
    Duplicate(String),
}

/// The tools an application declares while it runs, shared between the
/// thread that knows them (the UI thread, which sees `McpTool`s come and go)
/// and the server that lists them. The application replaces the whole set
/// at once, so a listing never sees half of a change.
#[derive(Debug, Default)]
pub struct AppTools {
    tools: RwLock<Arc<[ToolDef]>>,
    /// One more for each publish that changed what a client is offered.
    generation: AtomicU64,
    /// Rung when `generation` moves, for a connection that tells its
    /// client (`notifications/tools/list_changed`).
    #[cfg(feature = "server")]
    changed: tokio::sync::Notify,
}

impl AppTools {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the application's tools with `tools`, in the order given.
    /// The same set again changes nothing: the application publishes its
    /// resources with its tools, and a client is told of the tools only.
    pub fn publish(&self, tools: Vec<ToolDef>) {
        // A writer that panicked left a whole set behind: publishing is
        // one assignment.
        let mut held = self.tools.write().unwrap_or_else(|e| e.into_inner());
        if held.len() == tools.len() && held.iter().zip(&tools).all(|(a, b)| a.offered_as(b)) {
            return;
        }
        *held = tools.into();
        drop(held);
        self.generation.fetch_add(1, Ordering::AcqRel);
        #[cfg(feature = "server")]
        self.changed.notify_waiters();
    }

    /// The tools as last published.
    pub fn current(&self) -> Arc<[ToolDef]> {
        self.tools.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// How many times what is offered has changed.
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    /// Waits until the [`generation`](Self::generation) is no longer
    /// `seen`, and gives the new one.
    #[cfg(feature = "server")]
    pub async fn changed_since(&self, seen: u64) -> u64 {
        loop {
            // Asked for before the look, so a change in between still
            // rings it.
            let rung = self.changed.notified();
            let mut rung = std::pin::pin!(rung);
            rung.as_mut().enable();
            let now = self.generation();
            if now != seen {
                return now;
            }
            rung.await;
        }
    }
}

struct Entry {
    def: ToolDef,
    handler: ToolHandler,
}

/// Tools in registration order. The order is the wire order, so prompt caches
/// hit across sessions; nothing here sorts or hashes.
#[derive(Default)]
pub struct ToolRegistry {
    entries: Vec<Entry>,
    names: HashSet<Cow<'static, str>>,
    /// An application's own tools, listed after the server's.
    app: Option<Arc<AppTools>>,
}

impl std::fmt::Debug for ToolRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.entries.iter().map(|e| &e.def.name))
            .finish()
    }
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(
        &mut self,
        def: ToolDef,
        handler: ToolHandler,
    ) -> Result<(), ToolRegistryError> {
        if !self.names.insert(def.name.clone()) {
            return Err(ToolRegistryError::Duplicate(def.name.into_owned()));
        }
        self.entries.push(Entry { def, handler });
        Ok(())
    }

    /// Builder form of [`register`](Self::register) for static tool sets.
    ///
    /// # Panics
    /// On a duplicate name, which is a bug in the (static) registrant.
    #[must_use]
    pub fn with(mut self, def: ToolDef, handler: ToolHandler) -> Self {
        self.register(def, handler)
            .unwrap_or_else(|e| panic!("{e}"));
        self
    }

    /// Serves the tools an application publishes in `app` beside the
    /// registered ones. They are listed after them, and one named like a
    /// registered tool is left out: the server's own name wins.
    #[must_use]
    pub fn with_app(mut self, app: Arc<AppTools>) -> Self {
        self.app = Some(app);
        self
    }

    /// The application's tools this registry serves, if it serves any.
    pub fn app(&self) -> Option<&Arc<AppTools>> {
        self.app.as_ref()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Every registered tool, in registration order. An application's
    /// tools are not among them: see [`app_tools`](Self::app_tools).
    pub fn all(&self) -> impl Iterator<Item = &ToolDef> {
        self.entries.iter().map(|e| &e.def)
    }

    /// The application's tools as last published, without the ones whose
    /// name a registered tool has.
    pub fn app_tools(&self) -> Vec<ToolDef> {
        let Some(app) = &self.app else {
            return Vec::new();
        };
        app.current()
            .iter()
            .filter(|d| !self.names.contains(&d.name))
            .cloned()
            .collect()
    }

    /// Tools the caller may use: the registered ones in registration order,
    /// then the application's.
    pub fn visible(&self, caps: CapSet) -> Vec<ToolDef> {
        let may = |d: &ToolDef| d.required_cap.is_none_or(|c| caps.contains(c));
        let mut tools: Vec<ToolDef> = self.all().filter(|d| may(d)).cloned().collect();
        tools.extend(self.app_tools().into_iter().filter(may));
        tools
    }

    /// Registers a tool whose surface runs it itself (it overrides
    /// [`crate::McpSurface::call_tool`]): the registry lists it and checks
    /// the caller's capabilities, and has no handler to dispatch to.
    ///
    /// # Panics
    /// On a duplicate name, which is a bug in the (static) registrant.
    #[must_use]
    pub fn declare(self, def: ToolDef) -> Self {
        let name = def.name.clone();
        self.with(
            def,
            Arc::new(move |_, _| {
                Err(SurfaceError::new(
                    ErrorCode::Internal,
                    format!("tool `{name}` is run by its surface, not by the registry"),
                ))
            }),
        )
    }

    /// The tool `name`, if the caller may use it: the first half of
    /// [`call`](Self::call), for surfaces that run their tools themselves.
    ///
    /// The capability check uses the full registry, so a hidden tool answers
    /// `capability_denied` rather than pretending not to exist.
    ///
    /// An application's tools are found here too, after the registered ones.
    pub fn check(&self, name: &str, ctx: &CallCtx) -> Result<ToolDef, SurfaceError> {
        let def = match self.entries.iter().find(|e| e.def.name == name) {
            Some(entry) => entry.def.clone(),
            None => self
                .app_tools()
                .into_iter()
                .find(|d| d.name == name)
                .ok_or_else(|| SurfaceError::not_found(format!("unknown tool `{name}`")))?,
        };
        if let Some(cap) = def.required_cap
            && !ctx.caps.contains(cap)
        {
            return Err(denied(name, cap, ctx));
        }
        Ok(def)
    }

    /// Runs a tool: capability check, dispatch, response capping.
    ///
    /// The capability check uses the full registry, so a hidden tool answers
    /// `capability_denied` rather than pretending not to exist.
    pub fn call(&self, name: &str, ctx: &CallCtx, args: Value) -> (ToolOutput, Option<&ToolDef>) {
        let Some(entry) = self.entries.iter().find(|e| e.def.name == name) else {
            return (
                Err(SurfaceError::not_found(format!("unknown tool `{name}`"))),
                None,
            );
        };
        let def = &entry.def;
        if let Some(cap) = def.required_cap
            && !ctx.caps.contains(cap)
        {
            return (Err(denied(name, cap, ctx)), Some(def));
        }
        let out = (entry.handler)(ctx, args).map(|v| cap_result(v, def.per_copy_bytes()));
        (out, Some(def))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[derive(Deserialize, JsonSchema)]
    struct Echo {
        text: String,
    }

    fn registry() -> ToolRegistry {
        ToolRegistry::new()
            .with(
                ToolDef::new::<Echo>("echo", "Echo text back."),
                typed(|_, a: Echo| Ok(json!({ "text": a.text }))),
            )
            .with(
                ToolDef::new::<NoArgs>("write", "Needs fs.").requires(Cap::Fs),
                typed(|_, _: NoArgs| Ok(json!({}))),
            )
    }

    #[test]
    fn order_is_registration_order() {
        let r = registry();
        assert_eq!(
            r.all().map(|d| &*d.name).collect::<Vec<_>>(),
            ["echo", "write"]
        );
        assert_eq!(r.visible(CapSet::EMPTY).len(), 1);
        assert_eq!(r.visible(CapSet::of([Cap::Fs])).len(), 2);
    }

    fn app_tool(name: &str) -> ToolDef {
        let mut input = Map::new();
        input.insert("type".into(), json!("object"));
        ToolDef::app(name.into(), format!("The app's {name}."), input, None)
    }

    #[test]
    fn app_tools_come_after_the_registered_ones_and_need_app() {
        let app = Arc::new(AppTools::new());
        let r = registry().with_app(app.clone());
        app.publish(vec![app_tool("rename"), app_tool("echo")]);
        let names = |caps| {
            r.visible(caps)
                .into_iter()
                .map(|d| d.name.into_owned())
                .collect::<Vec<_>>()
        };
        // `echo` is the server's: the application's is left out.
        assert_eq!(names(CapSet::of([Cap::App])), ["echo", "rename"]);
        assert_eq!(names(CapSet::EMPTY), ["echo"]);
        let denied = r.check("rename", &CallCtx::new(CapSet::EMPTY)).unwrap_err();
        assert_eq!(denied.code, ErrorCode::CapabilityDenied);
        assert_eq!(denied.details.unwrap()["required"], "app");
        let ok = r.check("rename", &CallCtx::new(CapSet::of([Cap::App])));
        assert_eq!(ok.unwrap().description, "The app's rename.");
        app.publish(Vec::new());
        assert_eq!(
            r.check("rename", &CallCtx::new(CapSet::of([Cap::App])))
                .unwrap_err()
                .code,
            ErrorCode::NotFound
        );
    }

    #[test]
    fn a_long_app_description_is_cut_not_refused() {
        let mut input = Map::new();
        input.insert("type".into(), json!("object"));
        let def = ToolDef::app("t".into(), "é".repeat(400), input, None);
        assert_eq!(def.description.chars().count(), MAX_DESCRIPTION_CHARS);
        assert!(def.description.ends_with('…'));
    }

    #[test]
    fn duplicates_are_rejected() {
        let mut r = registry();
        let err = r.register(
            ToolDef::new::<NoArgs>("echo", "dup"),
            typed(|_, _: NoArgs| Ok(json!({}))),
        );
        assert!(matches!(err, Err(ToolRegistryError::Duplicate(name)) if name == "echo"));
    }

    #[test]
    fn denial_names_the_missing_capability() {
        let r = registry();
        let ctx = CallCtx::new(CapSet::EMPTY);
        let (out, _) = r.call("write", &ctx, Value::Null);
        let err = out.unwrap_err();
        assert_eq!(err.code, ErrorCode::CapabilityDenied);
        assert_eq!(err.details.unwrap()["required"], "fs");
    }

    #[test]
    fn bad_arguments_are_invalid_argument() {
        let r = registry();
        let ctx = CallCtx::new(CapSet::EMPTY);
        let (out, _) = r.call("echo", &ctx, json!({"nope": 1}));
        assert_eq!(out.unwrap_err().code, ErrorCode::InvalidArgument);
    }

    #[test]
    fn unknown_tool_is_not_found() {
        let r = registry();
        let (out, def) = r.call("x", &CallCtx::new(CapSet::EMPTY), Value::Null);
        assert_eq!(out.unwrap_err().code, ErrorCode::NotFound);
        assert!(def.is_none());
    }

    #[test]
    fn schemas_are_objects_without_meta_schema_uri() {
        let d = ToolDef::new::<NoArgs>("n", "d");
        assert_eq!(d.input_schema["type"], "object");
        assert!(!d.input_schema.contains_key("$schema"));
    }
}
