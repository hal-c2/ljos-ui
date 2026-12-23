//! The server's side of the inspector: what runs on the thread that talks
//! to clients.
//!
//! It never touches the application. A call is checked here (is there such
//! a tool, may this client use it, are the arguments right), put into the
//! bounded inbox of the UI thread, and awaited. The inbox's wake hook is
//! the only thing that makes the UI thread run for the inspector, so a
//! connected client that asks nothing costs the application nothing.

use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use ljos_engine::TurnMarker;
use ljos_mcp_core::{
    CallCtx, Cap, CapSet, ErrorCode, McpSurface, ResourceContent, ResourceDef, ResourceFuture,
    ServerMeta, SurfaceError, ToolFuture, ToolRegistry, ToolReply,
};
use ljos_runtime::{SendError, UiHandle};
use serde_json::{Value, json};
use tokio::sync::oneshot;

use super::app::{self, AppOffer};
use super::args::{self, Act, Allowed, App, Consent, INSTRUCTIONS, Kind, Resource, SERVER_NAME};
use super::holders::Holders;
use super::observe::{Mailboxes, Owners};
use super::redact::SharedMasks;
use super::reload::{ReloadFeed, ReloadState};
use super::watch::ChangeFeed;

/// Requests that may wait for the UI thread at one time (§19.5). One more
/// is answered `busy`.
pub const INBOX_CAPACITY: usize = 16;
/// Snapshots that may be in the making at one time (§19.7).
pub const MAX_SNAPSHOT_JOBS: usize = 2;

/// One of the [`MAX_SNAPSHOT_JOBS`] places, held until the snapshot is
/// answered or given up.
pub(crate) struct SlotGuard(Arc<AtomicUsize>);

impl SlotGuard {
    fn take(slots: &Arc<AtomicUsize>) -> Result<SlotGuard, SurfaceError> {
        let taken = slots.try_update(Ordering::AcqRel, Ordering::Acquire, |n| {
            (n < MAX_SNAPSHOT_JOBS).then_some(n + 1)
        });
        match taken {
            Ok(_) => Ok(SlotGuard(slots.clone())),
            Err(_) => Err(SurfaceError::new(
                ErrorCode::Busy,
                format!(
                    "{MAX_SNAPSHOT_JOBS} snapshots are already being written. Wait for one of \
                     them to be answered, then ask again"
                ),
            )),
        }
    }
}

impl Drop for SlotGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

impl fmt::Debug for SlotGuard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SlotGuard")
    }
}

pub(crate) type Answer = Result<ToolReply, SurfaceError>;

/// One request on its way to the UI thread.
#[derive(Debug)]
pub(crate) struct DevReq {
    pub(crate) kind: Kind,
    pub(crate) reply: oneshot::Sender<Answer>,
    /// The client has stopped waiting after this; answering later is work
    /// for nobody.
    pub(crate) deadline: Instant,
    pub(crate) slot: Option<SlotGuard>,
    /// The size each copy of the answer (text and JSON) may have.
    pub(crate) per_copy: usize,
    /// What the connection that asked may do: `app_status` lists it.
    pub(crate) caps: CapSet,
    /// The name the client gave itself; `None` for one that gave none and
    /// for the inspector's own requests.
    pub(crate) client: Option<String>,
}

/// The inspector as an MCP server sees it. `Send + Sync`: it holds the
/// sending end of the UI thread's inbox and nothing of the application.
pub struct InspectorSurface {
    registry: ToolRegistry,
    handle: UiHandle<DevReq>,
    snapshots: Arc<AtomicUsize>,
    timeout: Duration,
    feed: Arc<ReloadFeed>,
    changes: Arc<ChangeFeed>,
    holders: Arc<Holders>,
    /// What the UI thread is doing, once the inspector has seen the
    /// engine: a request it does not answer in time is answered with it.
    marker: Arc<OnceLock<TurnMarker>>,
    /// The secret book's masks, for the mailboxes told here.
    masks: Arc<SharedMasks>,
    /// What the application offers agents itself, as the UI thread last
    /// published it.
    app: Arc<AppOffer>,
}

impl fmt::Debug for InspectorSurface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InspectorSurface")
            .field("tools", &self.registry.len())
            .field("timeout", &self.timeout)
            .finish_non_exhaustive()
    }
}

/// The capabilities of `caps` for a person to read, `none` for none.
pub(crate) fn caps_listed(caps: CapSet) -> String {
    if caps.iter().next().is_none() {
        return "none".to_string();
    }
    caps.iter()
        .map(|c| c.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The refusal of a tool whose capability the connection does not hold. It
/// names the capability and says how to be given it: a client cannot ask
/// for more than it was started with, so the person who starts the
/// application has to.
fn refusal(what: &str, needs: Cap, held: CapSet) -> SurfaceError {
    let grant = held
        .with(needs)
        .iter()
        .map(|c| c.as_str())
        .collect::<Vec<_>>()
        .join(",");
    let have = caps_listed(held);
    let never = if needs == Cap::Eval {
        " (`eval` is never implied by another capability; it has to be named)"
    } else {
        ""
    };
    SurfaceError::new(
        ErrorCode::CapabilityDenied,
        format!(
            "{what} needs the `{needs}` capability{never}, and this connection holds: {have}. \
             Start the application with `--mcp={grant}` to grant it"
        ),
    )
    .with_details(json!({
        "required": needs.as_str(),
        "granted": held,
    }))
}

impl InspectorSurface {
    pub(crate) fn new(
        handle: UiHandle<DevReq>,
        timeout: Duration,
        feed: Arc<ReloadFeed>,
        changes: Arc<ChangeFeed>,
        marker: Arc<OnceLock<TurnMarker>>,
        masks: Arc<SharedMasks>,
        app: Arc<AppOffer>,
    ) -> Self {
        let release = handle.clone();
        let holders = Holders::new(move |holder| release_holder(&release, holder));
        InspectorSurface {
            registry: args::registry().with_app(app.tools.clone()),
            handle,
            snapshots: Arc::new(AtomicUsize::new(0)),
            timeout,
            feed,
            changes,
            holders,
            marker,
            masks,
            app,
        }
    }

    /// Waits until a reload newer than `after` was applied or one has
    /// failed, for at most `wait_ms`. Whether it had to wait.
    ///
    /// It sleeps on the reload feed and on one deadline, and wakes nobody:
    /// the host publishes every outcome it observes, and it observes one
    /// whenever the watcher wakes it. A timer that poked the UI thread
    /// meanwhile would make an idle application run for a client that only
    /// waits.
    async fn wait_for_reload(&self, after: u64, wait_ms: u64) -> bool {
        let mut rx = self.feed.subscribe();
        let start: ReloadState = rx.borrow().clone();
        let arrived = |s: &ReloadState| s.generation > after || s.seq != start.seq;
        if arrived(&start) {
            return false;
        }
        let waiting = async {
            loop {
                match rx.changed().await {
                    Ok(()) if arrived(&rx.borrow()) => return,
                    Ok(()) => {}
                    // The application is gone.
                    Err(_) => return,
                }
            }
        };
        let _ = tokio::time::timeout(Duration::from_millis(wait_ms), waiting).await;
        true
    }

    async fn ask(&self, kind: Kind, per_copy: usize, ctx: &CallCtx) -> Answer {
        let answer = self.send(kind, per_copy, ctx, self.timeout)?;
        self.answered(answer).await
    }

    /// Puts a request in the UI thread's inbox, to be answered within
    /// `wait`, and gives where its answer comes.
    fn send(
        &self,
        kind: Kind,
        per_copy: usize,
        ctx: &CallCtx,
        wait: Duration,
    ) -> Result<oneshot::Receiver<Answer>, SurfaceError> {
        let slot = if kind.is_snapshot() {
            Some(SlotGuard::take(&self.snapshots)?)
        } else {
            None
        };
        let (reply, answer) = oneshot::channel();
        let request = DevReq {
            kind,
            reply,
            deadline: Instant::now() + wait,
            slot,
            per_copy,
            caps: ctx.caps,
            client: ctx.client.clone(),
        };
        if let Err(e) = self.handle.send(request) {
            return Err(if e.is_full() {
                SurfaceError::new(
                    ErrorCode::Busy,
                    format!(
                        "{INBOX_CAPACITY} requests are already waiting for the application's UI \
                         thread. Nothing was done; ask again in a moment"
                    ),
                )
            } else {
                SurfaceError::new(
                    ErrorCode::AppFaulted,
                    "the application is no longer running, so there is nothing to inspect",
                )
            });
        }
        Ok(answer)
    }

    /// The answer of a request [`send`](Self::send) put in, waited for as
    /// long as the inspector waits for the UI thread.
    async fn answered(&self, answer: oneshot::Receiver<Answer>) -> Answer {
        match tokio::time::timeout(self.timeout, answer).await {
            Ok(Ok(answer)) => answer,
            // The UI thread dropped the request without answering: the
            // application went away while it was queued.
            Ok(Err(_)) => Err(SurfaceError::new(
                ErrorCode::AppFaulted,
                "the application stopped before it answered",
            )),
            Err(_) => Err(self.not_answered()),
        }
    }

    /// A request the UI thread did not answer in time, with the turn it is
    /// in when the marker says: what started it, how long ago, and where
    /// it is.
    fn not_answered(&self) -> SurfaceError {
        let waited = self.timeout.as_millis();
        let Some(turn) = self.marker.get().and_then(TurnMarker::in_progress) else {
            return SurfaceError::new(
                ErrorCode::Timeout,
                format!(
                    "the application's UI thread did not answer within {waited} ms. It may be \
                     busy or blocked; `app_logs` may say why once it answers again"
                ),
            );
        };
        SurfaceError::new(
            ErrorCode::Timeout,
            format!(
                "the application's UI thread did not answer within {waited} ms: it is busy in \
                 turn {}, started by {} {} ms ago, now in phase {}. `app_logs` may say more once \
                 it answers again",
                turn.turn,
                turn.started_by,
                turn.running.as_millis(),
                turn.phase
            ),
        )
        .with_details(json!({
            "turn": {
                "turn": turn.turn,
                "started_by": turn.started_by,
                "running_ms": turn.running.as_millis() as u64,
                "phase": turn.phase.name(),
            }
        }))
    }

    /// Runs a tool on its way to the UI thread, or here when it needs not
    /// go there. What it answers is capped by [`McpSurface::call_tool`].
    async fn run(&self, name: &str, ctx: &CallCtx, args: Value, per_copy: usize) -> Answer {
        if !args::TOOLS.contains(&name) {
            if let Some(def) = self
                .registry
                .app_tools()
                .into_iter()
                .find(|d| d.name == name)
            {
                return self.run_app(def, ctx, args, per_copy).await;
            }
            // Says which tools there are.
            return args::parse(name, Value::Null).map(|_| ToolReply::from(Value::Null));
        }
        // The capability is checked before the arguments are read, so
        // that a connection that may not use a tool learns nothing about
        // it but that.
        let def = self.registry.all().find(|d| d.name == name);
        if let Some(needs) = def.and_then(|d| d.required_cap)
            && !ctx.caps.contains(needs)
        {
            return Err(refusal(&format!("tool `{name}`"), needs, ctx.caps));
        }
        let kind = args::parse(name, args)?;
        // An audit that acts presses and toggles as input does, and runs
        // the application's handlers: inspecting alone does not allow it.
        if let Kind::Audit(a) = &kind
            && a.act
            && !ctx.caps.contains(Cap::Input)
        {
            return Err(refusal("`app_audit` with `act`", Cap::Input, ctx.caps));
        }
        if let Kind::Processes(a) = &kind
            && !a.wants_the_ui_thread()
        {
            // Read here, so a UI thread that is stuck still shows its
            // inbox filling up. A worker's inbox, named after its owner,
            // waits for the UI thread to look at what the fields hold,
            // and is withheld when it does not answer. What is told is
            // the sample that was asked whether it names an owner.
            let mailboxes = Mailboxes::sample(a);
            if !mailboxes.name_an_owner() {
                return Ok(super::observe::with_mailboxes(
                    ToolReply::from(json!({})),
                    mailboxes,
                    a,
                    Owners::Told,
                    per_copy,
                    &self.masks.get(),
                ));
            }
        }
        if let Kind::Watch(a) = &kind {
            let wait = a.wait_ms.unwrap_or(super::watch::DEFAULT_WAIT_MS);
            let holding = a
                .holder
                .as_deref()
                .map(|h| self.holders.watching(h, Duration::from_millis(wait)));
            // Sleeps here until the UI thread has something to tell:
            // a watch never wakes it.
            let reply = super::watch::watch(&self.changes, a).await;
            if let Some(holding) = holding {
                holding.answered();
            }
            return Ok(reply);
        }
        match &kind {
            Kind::Act(Act::Batch(steps)) => {
                // Everything a batch will do is allowed before any of it is.
                for (i, (tool, act)) in steps.iter().enumerate() {
                    if let Some(&needs) = act.needs().iter().find(|&&c| !ctx.caps.contains(c)) {
                        return Err(refusal(
                            &format!("step {i} of the batch (`{tool}`)"),
                            needs,
                            ctx.caps,
                        ));
                    }
                }
            }
            // What the arguments ask for may need more than the tool
            // does: a binding is script.
            Kind::Act(act) => {
                if let Some(&needs) = act.needs().iter().find(|&&c| !ctx.caps.contains(c)) {
                    return Err(refusal(
                        &format!("tool `{name}` with these arguments"),
                        needs,
                        ctx.caps,
                    ));
                }
            }
            _ => {}
        }
        let mut waited = None;
        if let Kind::Status(a) = &kind
            && let Some(after) = a.after_reload
        {
            waited = Some(self.wait_for_reload(after, a.wait_ms.unwrap_or(0)).await);
        }
        // Sampled before the UI thread is asked: workers start on the UI
        // thread, so every worker's inbox in it has an owner whose fields
        // the UI thread looks at when it answers. One that starts while it
        // answers is not in it, and is told by the next call.
        let processes = match &kind {
            Kind::Processes(a) if a.wants_mailboxes() => Some((a.clone(), Mailboxes::sample(a))),
            _ => None,
        };
        let holds = match &kind {
            Kind::Trace(a) if a.target.is_some() && !a.stop => a.holder.clone(),
            Kind::Frames(a) if a.record == Some(true) => a.holder.clone(),
            Kind::Objects(a) if a.model.is_some() || a.mark => a.holder.clone(),
            _ => None,
        };
        let advises = matches!(&kind, Kind::Frames(a) if a.script);
        let answer = self.ask(kind, per_copy, ctx).await;
        if let Some((a, before)) = processes {
            return match answer {
                // Masked with what the UI thread found when it looked at
                // the fields. A worker whose owner went before it looked
                // has ended by now, and is not told: its owner's name may
                // hold what a field that went with it held.
                Ok(reply) => Ok(super::observe::with_mailboxes(
                    reply,
                    before.still_running(),
                    &a,
                    Owners::Told,
                    per_copy,
                    &self.masks.get(),
                )),
                // A UI thread that does not answer is what the
                // mailboxes are looked at for: they are still told. A
                // worker's inbox is not: its owner's name may hold what a
                // field the UI thread never looked at holds.
                Err(e) if matches!(e.code, ErrorCode::Timeout | ErrorCode::Busy) => {
                    let reply = ToolReply::from(json!({ "ui_thread": e.message.clone() }))
                        .with_text(e.message);
                    Ok(super::observe::with_mailboxes(
                        reply,
                        Mailboxes::sample(&a),
                        &a,
                        Owners::Withheld,
                        per_copy,
                        &self.masks.get(),
                    ))
                }
                Err(e) => Err(e),
            };
        }
        let mut reply = answer?;
        if let Some(holder) = holds {
            self.holders.holds(&holder);
        }
        if advises {
            reply = super::script::advise(reply).await;
        }
        if let Some(waited) = waited {
            reply.structured["reload"]["waited"] = json!(waited);
        }
        Ok(reply)
    }

    /// Calls a tool the application offers: allowed, then held to its
    /// schema, then asked of the UI thread.
    async fn run_app(
        &self,
        def: ljos_mcp_core::ToolDef,
        ctx: &CallCtx,
        args: Value,
        per_copy: usize,
    ) -> Answer {
        let name = &*def.name;
        if !ctx.caps.contains(Cap::App) {
            return Err(refusal(&format!("tool `{name}`"), Cap::App, ctx.caps));
        }
        // A call with no arguments is a call with none of them.
        let args = match args {
            Value::Null => json!({}),
            args => args,
        };
        app::check(&def, &args)?;
        let tool = name.to_string();
        let args = args.to_string();
        let client = ctx.client.clone();
        let asks = self.app.asks(name);
        if asks && let Some(why) = answers_for_itself(name, ctx.caps) {
            return Err(why);
        }
        if !asks {
            let call = App::Call {
                tool,
                args,
                client,
                consent: None,
            };
            return self.ask(Kind::App(call), per_copy, ctx).await;
        }
        // The person's time to answer is waited for first, then the call's
        // as any other's: a slow yes does not eat into the call's time.
        // With no one consent the UI thread refuses at once, so the wait
        // is only the UI thread's.
        let bound = self.app.consent_bound().unwrap_or(self.timeout);
        let id = self.app.next_request();
        let (allowed, yes) = Allowed::new();
        let call = App::Call {
            tool,
            args,
            client,
            consent: Some(Consent {
                id,
                wait_ms: u32::try_from(bound.as_millis()).unwrap_or(u32::MAX),
                allowed,
            }),
        };
        let mut answer = self.send(Kind::App(call), per_copy, ctx, bound + self.timeout)?;
        // Withdraws the request if this stops waiting before the person
        // answered: on running out of time, and when the agent goes.
        let mut withdraw = Withdraw {
            handle: Some(self.handle.clone()),
            id,
        };
        let mut yes = yes;
        let out_of_time = tokio::time::sleep(bound);
        tokio::pin!(out_of_time);
        tokio::select! {
            biased;
            // Answered before it was allowed: refused, or gone.
            got = &mut answer => {
                withdraw.handle = None;
                return match got {
                    Ok(answer) => answer,
                    Err(_) => Err(SurfaceError::new(
                        ErrorCode::AppFaulted,
                        "the application stopped before it answered",
                    )),
                };
            }
            // Allowed, or no longer asked about: the answer says which.
            _ = &mut yes => withdraw.handle = None,
            () = &mut out_of_time => {
                // Closed before it is looked at, so a yes rung from now on
                // is not heard and runs nothing. One rung before the close
                // was heard: its tool is running, and the agent is told
                // what it gave, not that it was refused.
                yes.close();
                if yes.try_recv().is_err() {
                    return Err(SurfaceError::new(
                        ErrorCode::ConsentDenied,
                        format!(
                            "the tool `{name}` was not called: its application's person did not \
                             answer whether it may run within {} ms. Ask them, then call it again",
                            bound.as_millis()
                        ),
                    ));
                }
                withdraw.handle = None;
            }
        }
        self.answered(answer).await
    }
}

/// Why an agent holding `caps` may not have its person asked whether the
/// tool `name` may run, if it may not: it can answer the question itself.
///
/// DECISION: refused for any grant beyond `inspect` and `app`, whichever
/// connection the agent asks or acts through. Input clicks the dialog's
/// button; mutate and eval set what it reads, or leave a timer or binding
/// that answers once it opens; fs can rewrite the consent, and run can
/// drive the screen. Refusing only the asking client's input while it
/// waits would miss all of these, and every client of an inspector holds
/// its grant under a name it gives itself. A capability added later is
/// held to the same rule until it is shown to leave the person's answer
/// theirs.
fn answers_for_itself(name: &str, caps: CapSet) -> Option<SurfaceError> {
    let acts: Vec<String> = caps
        .iter()
        .filter(|cap| !matches!(cap, Cap::Inspect | Cap::App))
        .map(|cap| format!("`{cap}`"))
        .collect();
    if acts.is_empty() {
        return None;
    }
    Some(SurfaceError::new(
        ErrorCode::ConsentDenied,
        format!(
            "the tool `{name}` was not called: it asks the application's person first, and an \
             agent that holds {} could give that answer itself. Its person is asked only for an \
             agent that holds nothing but `app` and `inspect`",
            acts.join(", ")
        ),
    ))
}

/// Withdraws a request from its person when dropped still holding the
/// inbox. A full inbox makes the withdrawal wait for room rather than drop
/// it: the person's dialog would otherwise stay open. Their late answer
/// finds nobody waiting either way and runs nothing.
struct Withdraw {
    handle: Option<UiHandle<DevReq>>,
    id: i32,
}

impl Drop for Withdraw {
    fn drop(&mut self) {
        let Some(handle) = self.handle.take() else {
            return;
        };
        let (reply, _answer) = oneshot::channel();
        let request = DevReq {
            kind: Kind::App(App::Withdraw { id: self.id }),
            reply,
            deadline: Instant::now(),
            slot: None,
            per_copy: 0,
            caps: CapSet::default(),
            client: None,
        };
        // Queued now when there is room, so the person stops being asked
        // on the UI thread's next turn. Without a runtime the server is
        // ending, and the application with it.
        let Err(SendError::Full(request)) = handle.send(request) else {
            return;
        };
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        runtime.spawn(async move {
            let _ = handle.send_async(request).await;
        });
    }
}

impl McpSurface for InspectorSurface {
    fn meta(&self) -> ServerMeta {
        ServerMeta {
            name: SERVER_NAME,
            version: env!("CARGO_PKG_VERSION"),
            instructions: INSTRUCTIONS.to_string(),
        }
    }

    fn tools(&self) -> &ToolRegistry {
        &self.registry
    }

    fn call_tool<'a>(&'a self, name: &'a str, ctx: &'a CallCtx, args: Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let per_copy = self
                .registry
                .all()
                .find(|d| d.name == name)
                .map_or(ljos_mcp_core::DEFAULT_RESULT_BYTES / 2, |d| {
                    d.per_copy_bytes()
                });
            // The registry caps what its handlers answer; these tools are
            // run here, so every answer is capped here, however it came.
            self.run(name, ctx, args, per_copy)
                .await
                .map(|reply| reply.capped(per_copy))
        })
    }

    fn resources(&self, ctx: &CallCtx) -> Vec<ResourceDef> {
        let mut resources = Vec::new();
        if ctx.caps.contains(Cap::Inspect) {
            resources.extend(Resource::ALL.into_iter().map(|r| ResourceDef {
                uri: r.uri().to_string(),
                name: r.name().to_string(),
                description: r.description().to_string(),
                mime_type: r.mime().into(),
            }));
        }
        if ctx.caps.contains(Cap::App) {
            // The inspector's own URIs are its: one the application also
            // offers is not listed twice.
            resources.extend(
                self.app
                    .resources()
                    .iter()
                    .filter(|r| Resource::of(&r.uri).is_none())
                    .cloned(),
            );
        }
        resources
    }

    fn read_resource_async<'a>(&'a self, uri: &'a str, ctx: &'a CallCtx) -> ResourceFuture<'a> {
        Box::pin(async move {
            let Some(resource) = Resource::of(uri) else {
                if let Some(def) = self.app.resource(uri) {
                    if !ctx.caps.contains(Cap::App) {
                        return Err(refusal(&format!("resource `{uri}`"), Cap::App, ctx.caps));
                    }
                    let reply = self
                        .ask(
                            Kind::App(App::Read {
                                uri: uri.to_string(),
                            }),
                            ljos_mcp_core::DEFAULT_RESULT_BYTES / 2,
                            ctx,
                        )
                        .await?
                        .capped(ljos_mcp_core::DEFAULT_RESULT_BYTES / 2);
                    return Ok(vec![ResourceContent {
                        uri: uri.to_string(),
                        mime_type: def.mime_type,
                        text: reply.text.unwrap_or_default(),
                    }]);
                }
                let all: Vec<&str> = Resource::ALL.into_iter().map(Resource::uri).collect();
                return Err(SurfaceError::not_found(format!(
                    "no resource `{uri}`. This inspector has: {}",
                    all.join(", ")
                )));
            };
            if !ctx.caps.contains(Cap::Inspect) {
                return Err(SurfaceError::new(
                    ErrorCode::CapabilityDenied,
                    format!("resource `{uri}` needs the `inspect` capability"),
                ));
            }
            let reply = self
                .ask(
                    Kind::Resource(resource),
                    ljos_mcp_core::DEFAULT_RESULT_BYTES / 2,
                    ctx,
                )
                .await?;
            let text = match reply.text {
                Some(text) => text,
                None => reply.structured.to_string(),
            };
            Ok(vec![ResourceContent {
                uri: uri.to_string(),
                mime_type: resource.mime().into(),
                text,
            }])
        })
    }
}

/// Lets go of what `holder` held: its traces, its recordings and the
/// model it followed, in one request, so that a holder that leaves takes
/// one place in the inbox, as any client's call does. A full inbox makes it
/// wait for room rather than drop it: what it held would otherwise stay
/// until someone stopped it. The answer is awaited, since the UI thread
/// skips a request nobody waits for.
fn release_holder(handle: &UiHandle<DevReq>, holder: String) {
    // Without a runtime the server is ending, and nobody holds anything.
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return;
    };
    let handle = handle.clone();
    runtime.spawn(async move {
        let (reply, answer) = oneshot::channel();
        let request = DevReq {
            kind: Kind::Release(holder),
            reply,
            // A release is owed whenever it arrives; the UI thread does not
            // hold it to a deadline.
            deadline: Instant::now(),
            slot: None,
            per_copy: ljos_mcp_core::DEFAULT_RESULT_BYTES / 2,
            caps: CapSet::of([Cap::Inspect]),
            client: None,
        };
        // Disconnected: the application is gone, and what it held with it.
        if handle.send_async(request).await.is_ok() {
            let _ = answer.await;
        }
    });
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;

    use ljos_runtime::{DrainBudget, SystemClock, UiInbox};

    use super::*;

    fn waiting() -> DevReq {
        DevReq {
            kind: Kind::Metrics,
            reply: oneshot::channel().0,
            deadline: Instant::now(),
            slot: None,
            per_copy: 0,
            caps: CapSet::of([Cap::Inspect]),
            client: None,
        }
    }

    fn kinds(inbox: &UiInbox<DevReq>) -> Vec<Kind> {
        let mut got = Vec::new();
        inbox.drain(DrainBudget::UNLIMITED, &SystemClock::new(), |r| {
            got.push(r.kind)
        });
        got
    }

    /// A worker's inbox, named after an owner whose name holds what a
    /// field hides, and the worker's thread: each test's own, as tests
    /// share the mailboxes listed. It ends when its [`Worker`] does, as
    /// a real worker's inbox ends when the worker does: a sample taken
    /// at that moment may still hold the probe.
    struct OwnedInbox {
        name: &'static str,
        thread: &'static str,
        running: AtomicBool,
    }

    impl ljos_runtime::observe::MailboxProbe for OwnedInbox {
        fn sample(self: Arc<Self>, _peek: usize) -> Option<ljos_runtime::observe::MailboxSample> {
            self.running
                .load(Ordering::SeqCst)
                .then(|| ljos_runtime::observe::MailboxSample {
                    name: self.name.to_owned().into(),
                    thread: Some(self.thread.into()),
                    capacity: 4,
                    ..Default::default()
                })
        }
    }

    /// The worker that owns an [`OwnedInbox`], listed while it lives.
    struct Worker(Arc<OwnedInbox>);

    impl Worker {
        fn start(name: &'static str, thread: &'static str) -> Self {
            let inbox = Arc::new(OwnedInbox {
                name,
                thread,
                running: AtomicBool::new(true),
            });
            let probe: Arc<dyn ljos_runtime::observe::MailboxProbe> = inbox.clone();
            ljos_runtime::observe::register(Arc::downgrade(&probe));
            Worker(inbox)
        }
    }

    impl Drop for Worker {
        fn drop(&mut self) {
            self.0.running.store(false, Ordering::SeqCst);
        }
    }

    /// A UI thread that does not answer has not looked at the fields, so
    /// the masks cannot know what an owner's name holds: a worker's inbox
    /// is withheld, and the UI thread's own are still told. Each is asked
    /// for by name: the process has more mailboxes than the answer has
    /// room for, here its own crowd and beside it what other tests make,
    /// and those registered last are counted and not listed.
    #[tokio::test]
    async fn a_worker_inbox_is_withheld_when_the_ui_thread_does_not_answer() {
        const WORKER: &str = "surface-test w unlearned-secret (rest.js)";
        const ROOM: usize = 4 * 1024;
        let (_inbox, handle) = UiInbox::channel(INBOX_CAPACITY);
        let _crowd: Vec<_> = (0..32)
            .map(|_| {
                handle.batch::<()>(
                    "surface-test.crowd",
                    2,
                    ljos_runtime::BatchPolicy::DropOldest,
                )
            })
            .collect();
        let worker = Worker::start(WORKER, "ljos-worker-surface-test-unanswered");
        let _ui = handle.batch::<()>("surface-test.ui", 2, ljos_runtime::BatchPolicy::DropOldest);
        let surface = InspectorSurface::new(
            handle,
            Duration::from_millis(50),
            ReloadFeed::new(),
            ChangeFeed::new(),
            Arc::new(OnceLock::new()),
            Arc::new(SharedMasks::default()),
            super::super::app::AppOffer::new(),
        );
        let ctx = CallCtx::new(CapSet::of([Cap::Inspect]));
        for args in [json!({ "kind": "mailbox" }), json!({})] {
            for (name, listed) in [
                (None, None),
                (Some("surface-test.ui"), Some(1)),
                (Some(WORKER), Some(0)),
            ] {
                let mut args = args.clone();
                if let Some(name) = name {
                    args["mailbox"] = json!(name);
                }
                let reply = surface
                    .run("app_processes", &ctx, args.clone(), ROOM)
                    .await
                    .unwrap();
                let s = &reply.structured;
                let all = format!("{s} {}", reply.text.as_deref().unwrap_or_default());
                assert!(!all.contains("unlearned-secret"), "{args}: {all}");
                assert!(s["mailboxes_withheld"].as_u64() >= Some(1), "{args}: {all}");
                match listed {
                    Some(n) => {
                        let rows = s["mailboxes"].as_array().unwrap();
                        assert_eq!(rows.len(), n, "{args}: {all}");
                        assert!(rows.iter().all(|m| m["name"] == *name.unwrap()), "{all}");
                    }
                    None => assert!(
                        s["mailboxes_left_out"].as_u64() >= Some(1),
                        "the crowd fits, so this shows nothing: {args}: {all}"
                    ),
                }
            }
        }
        drop(worker);
    }

    /// A worker that starts while the UI thread answers has an owner
    /// whose fields the UI thread looked at before it was there: what the
    /// masks learned cannot cover its name, so it is not told. It is asked
    /// for by name: in a list of all, one that is crowded out would look
    /// the same as one that is not told.
    #[tokio::test]
    async fn a_worker_that_starts_while_the_ui_thread_answers_is_not_told() {
        let (woken, wakes) = std::sync::mpsc::channel::<()>();
        let woken = std::sync::Mutex::new(woken);
        let (inbox, handle) = UiInbox::channel_with_wake(
            INBOX_CAPACITY,
            Arc::new(move || {
                let _ = woken.lock().unwrap().send(());
            }),
        );
        let ui = std::thread::spawn(move || {
            let mut started = Vec::new();
            while started.is_empty() && wakes.recv().is_ok() {
                inbox.drain(DrainBudget::UNLIMITED, &SystemClock::new(), |r: DevReq| {
                    started.push(Worker::start(
                        "surface-test w late-secret (late.js)",
                        "ljos-worker-surface-test-late",
                    ));
                    let _ = r
                        .reply
                        .send(Ok(ToolReply::from(json!({ "processes": [] }))));
                });
            }
            started
        });
        let surface = InspectorSurface::new(
            handle,
            Duration::from_secs(30),
            ReloadFeed::new(),
            ChangeFeed::new(),
            Arc::new(OnceLock::new()),
            Arc::new(SharedMasks::default()),
            super::super::app::AppOffer::new(),
        );
        let ctx = CallCtx::new(CapSet::of([Cap::Inspect]));
        let args = json!({ "mailbox": "surface-test w late-secret (late.js)" });
        let reply = surface
            .run("app_processes", &ctx, args, 64 * 1024)
            .await
            .unwrap();
        let started = ui.join().unwrap();
        let all = format!("{} {}", reply.structured, reply.text.unwrap_or_default());
        assert_eq!(reply.structured["mailboxes"], json!([]), "{all}");
        assert!(all.contains("no mailbox by that name"), "{all}");
        assert!(!all.contains("late-secret"), "{all}");
        drop(started);
    }

    /// A worker whose owner is destroyed while the UI thread answers ends
    /// with it, and the field its owner's name was bound to may have gone
    /// before the UI thread looked: what the masks learned cannot cover
    /// its name, so it is not told. It is asked for by name, which the
    /// mailboxes other tests make cannot crowd out of the answer. A
    /// sample another caller takes at that moment holds the inbox's probe
    /// (`observe::mailboxes` upgrades every probe it samples), and the
    /// inbox has ended all the same.
    #[tokio::test]
    async fn a_worker_whose_owner_goes_while_the_ui_thread_answers_is_not_told() {
        let worker = Worker::start(
            "surface-test w gone-secret (gone.js)",
            "ljos-worker-surface-test-gone",
        );
        let sampling: Arc<dyn ljos_runtime::observe::MailboxProbe> = worker.0.clone();
        let (woken, wakes) = std::sync::mpsc::channel::<()>();
        let woken = std::sync::Mutex::new(woken);
        let (inbox, handle) = UiInbox::channel_with_wake(
            INBOX_CAPACITY,
            Arc::new(move || {
                let _ = woken.lock().unwrap().send(());
            }),
        );
        let ui = std::thread::spawn(move || {
            let mut owner = Some(worker);
            while owner.is_some() && wakes.recv().is_ok() {
                inbox.drain(DrainBudget::UNLIMITED, &SystemClock::new(), |r: DevReq| {
                    // The owner, and the worker with it, go before the
                    // fields are looked at.
                    drop(owner.take());
                    let _ = r
                        .reply
                        .send(Ok(ToolReply::from(json!({ "processes": [] }))));
                });
            }
        });
        let surface = InspectorSurface::new(
            handle,
            Duration::from_secs(30),
            ReloadFeed::new(),
            ChangeFeed::new(),
            Arc::new(OnceLock::new()),
            Arc::new(SharedMasks::default()),
            super::super::app::AppOffer::new(),
        );
        let ctx = CallCtx::new(CapSet::of([Cap::Inspect]));
        let args = json!({
            "kind": "mailbox",
            "mailbox": "surface-test w gone-secret (gone.js)",
        });
        let reply = surface
            .run("app_processes", &ctx, args, 64 * 1024)
            .await
            .unwrap();
        ui.join().unwrap();
        assert_eq!(
            reply.structured["mailboxes"],
            json!([]),
            "{}",
            reply.structured
        );
        let text = reply.text.unwrap_or_default();
        assert!(text.contains("no mailbox by that name"), "{text}");
        assert!(!text.contains("gone-secret"), "{text}");
        drop(sampling);
    }

    #[tokio::test]
    async fn a_holder_is_released_in_one_request() {
        let (inbox, handle) = UiInbox::channel(INBOX_CAPACITY);
        release_holder(&handle, "a".into());
        tokio::task::yield_now().await;
        let got = kinds(&inbox);
        assert!(
            matches!(got.as_slice(), [Kind::Release(h)] if h == "a"),
            "{got:?}"
        );
    }

    #[tokio::test]
    async fn a_withdrawal_waits_for_room_in_a_full_inbox() {
        let (inbox, handle) = UiInbox::channel(INBOX_CAPACITY);
        for _ in 0..INBOX_CAPACITY {
            handle.send(waiting()).unwrap();
        }
        drop(Withdraw {
            handle: Some(handle.clone()),
            id: 7,
        });
        tokio::task::yield_now().await;
        assert_eq!(kinds(&inbox).len(), INBOX_CAPACITY);
        tokio::task::yield_now().await;
        let got = kinds(&inbox);
        assert!(
            matches!(got.as_slice(), [Kind::App(App::Withdraw { id: 7 })]),
            "{got:?}"
        );
    }

    #[tokio::test]
    async fn a_release_waits_for_room_in_a_full_inbox() {
        let (inbox, handle) = UiInbox::channel(INBOX_CAPACITY);
        for _ in 0..INBOX_CAPACITY {
            handle.send(waiting()).unwrap();
        }
        release_holder(&handle, "a".into());
        tokio::task::yield_now().await;
        assert_eq!(kinds(&inbox).len(), INBOX_CAPACITY);
        tokio::task::yield_now().await;
        let got = kinds(&inbox);
        assert!(
            matches!(got.as_slice(), [Kind::Release(h)] if h == "a"),
            "{got:?}"
        );
    }
}
