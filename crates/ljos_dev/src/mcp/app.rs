//! The tools and resources the application offers itself (`Ljos.Mcp`,
//! docs/ARCHITECTURE.md §19.8), served beside the inspector's own.
//!
//! The UI thread publishes what is offered when it changes
//! ([`AppOffer::publish`], from [`Inspector::observe`](super::Inspector)),
//! and the server's thread reads the copy: listing the tools never waits
//! for the application. A call is checked against the tool's schema on the
//! server's thread, then goes to the UI thread through the inspector's
//! bounded inbox like any other request, and is answered when its promise
//! settles: a tool that waits on something wakes nothing while it waits.
//!
//! None of it is served without the `app` capability: what the application
//! offers is its own to offer, and the person who starts it decides
//! whether an agent may use it.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use ljos_engine::{Engine, ObjectId};
use ljos_mcp_core::{AppTools, ErrorCode, ResourceDef, SurfaceError, ToolDef, ToolReply, schema};
use serde_json::{Map, Value, json};
use tokio::sync::oneshot;

use super::args::{App, Consent};
use super::surface::Answer;
use super::watch::ChangeFeed;

/// What the application offers, as the server's thread reads it.
#[derive(Debug, Default)]
pub(crate) struct AppOffer {
    pub(crate) tools: Arc<AppTools>,
    resources: RwLock<Arc<[ResourceDef]>>,
    /// The `Ljos.Mcp` table's generation published last, on the UI
    /// thread; `None` before the first look.
    seen: std::sync::Mutex<Option<u64>>,
    /// The tools that ask their person before each call.
    asking: RwLock<Arc<[String]>>,
    /// How long the person has to answer, in milliseconds; 0 when the
    /// application has no one consent, as then the UI thread refuses at
    /// once.
    consent_ms: AtomicU32,
    /// How many requests for consent were made: the next one's number.
    requests: AtomicU32,
}

impl AppOffer {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// The resources offered now.
    pub(crate) fn resources(&self) -> Arc<[ResourceDef]> {
        self.resources
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Whether the tool `name` asks its person before each call.
    pub(crate) fn asks(&self, name: &str) -> bool {
        self.asking
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .any(|t| t == name)
    }

    /// How long a call of a tool that asks waits for its person's answer;
    /// `None` when there is no one consent, which the UI thread refuses at
    /// once.
    pub(crate) fn consent_bound(&self) -> Option<Duration> {
        match self.consent_ms.load(Ordering::Acquire) {
            0 => None,
            ms => Some(Duration::from_millis(u64::from(ms))),
        }
    }

    /// A number for a request for consent, which its withdrawal names.
    pub(crate) fn next_request(&self) -> i32 {
        // From 1 to i32::MAX and round again, so a script sees a plain
        // count.
        let n = self.requests.fetch_add(1, Ordering::Relaxed) % i32::MAX.unsigned_abs();
        i32::try_from(n).map_or(1, |n| n + 1)
    }

    /// The resource offered at `uri`.
    pub(crate) fn resource(&self, uri: &str) -> Option<ResourceDef> {
        self.resources().iter().find(|r| r.uri == uri).cloned()
    }

    /// Publishes what the application offers, when it changed since the
    /// last look: a comparison of two numbers on every other step.
    pub(crate) fn publish(&self, engine: &Engine) {
        let generation = ljos_quick::mcp::generation(engine);
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        if *seen == Some(generation) {
            return;
        }
        *seen = Some(generation);
        let mut tools: Vec<ToolDef> = Vec::new();
        let mut asking: Vec<String> = Vec::new();
        let consent_ms = ljos_quick::mcp::consent_timeout(engine);
        for tool in ljos_quick::mcp::tools(engine) {
            // The first of a name is the one called.
            if tools.iter().any(|t| t.name == tool.name) {
                continue;
            }
            if tool.asks {
                asking.push(tool.name.clone());
            }
            let input = input_of(&tool);
            let output = output_of(&tool);
            let def = ToolDef::app(tool.name, tool.description, input, output);
            // Listed with how long its person has, so a client waits for a
            // call of it that much longer. With no one consent it is
            // refused at once, and waits for nobody.
            tools.push(match consent_ms {
                Some(ms) if tool.asks => def.asking(Duration::from_millis(u64::from(ms))),
                _ => def,
            });
        }
        // Before the tools, so a call of one listed as asking finds its
        // bound.
        *self.asking.write().unwrap_or_else(|e| e.into_inner()) = Arc::from(asking);
        self.consent_ms
            .store(consent_ms.unwrap_or(0), Ordering::Release);
        self.tools.publish(tools);
        let mut resources: Vec<ResourceDef> = Vec::new();
        for resource in ljos_quick::mcp::resources(engine) {
            if resources.iter().any(|r| r.uri == resource.uri) {
                continue;
            }
            let name = if resource.name.is_empty() {
                resource.uri.clone()
            } else {
                resource.name
            };
            resources.push(ResourceDef {
                uri: resource.uri,
                name,
                description: resource.description,
                mime_type: resource.mime_type.into(),
            });
        }
        *self.resources.write().unwrap_or_else(|e| e.into_inner()) = Arc::from(resources);
    }
}

/// A schema's JSON, when it is an object.
fn object(text: &str) -> Option<Map<String, Value>> {
    match serde_json::from_str(text) {
        Ok(Value::Object(map)) => Some(map),
        _ => None,
    }
}

/// The `inputSchema` `tool` is offered with: its own, shaped as MCP's
/// arguments, which are an object.
fn input_of(tool: &ljos_quick::mcp::ToolEntry) -> Map<String, Value> {
    schema::arguments(
        tool.input_schema
            .as_deref()
            .and_then(object)
            .unwrap_or_default(),
    )
}

/// The `outputSchema` `tool` is offered with: its own, shaped as MCP's
/// structured content, which is an object.
fn output_of(tool: &ljos_quick::mcp::ToolEntry) -> Option<Map<String, Value>> {
    tool.output_schema
        .as_deref()
        .and_then(object)
        .map(schema::structured)
}

/// Checks `args` against `def`'s input schema before the application is
/// asked.
pub(crate) fn check(def: &ToolDef, args: &Value) -> Result<(), SurfaceError> {
    schema::validate(&def.input_schema, args).map_err(|e| {
        SurfaceError::new(
            ErrorCode::InvalidArgument,
            format!(
                "tool `{}` was not called: its arguments do not fit its schema, {e}",
                def.name
            ),
        )
    })
}

/// Checks `args` against what `found` takes now, right before it runs.
/// They were checked against the schema it was listed with; a binding may
/// have changed it since, and a person deciding whether it may run gives
/// one all the time it needs to.
fn still_fits(found: &ljos_quick::mcp::ToolEntry, args: &str) -> Result<(), SurfaceError> {
    let args: Value = serde_json::from_str(args).map_err(|e| {
        SurfaceError::new(
            ErrorCode::InvalidArgument,
            format!(
                "tool `{}` was not called: its arguments are not JSON, {e}",
                found.name
            ),
        )
    })?;
    schema::validate(&input_of(found), &args).map_err(|e| {
        SurfaceError::new(
            ErrorCode::InvalidArgument,
            format!(
                "tool `{}` was not called: what it takes changed while the call waited, and \
                 its arguments no longer fit, {e}. List the tools again, then call it",
                found.name
            ),
        )
    })
}

/// Answers `call` on the UI thread: now when it cannot start, else when
/// its promise settles.
pub(crate) fn answer_on_ui(
    engine: &Engine,
    changes: &Arc<ChangeFeed>,
    call: App,
    reply: oneshot::Sender<Answer>,
) {
    match call {
        App::Call {
            tool,
            args,
            client,
            consent,
        } => {
            let found = match found_tool(engine, &tool) {
                Ok(found) => found,
                Err(gone) => {
                    let _ = reply.send(Err(gone));
                    return;
                }
            };
            match (found.asks, consent) {
                (false, consent) => {
                    // A tool that stopped asking since it was listed runs
                    // as one that never asked, if the server still waits.
                    if let Some(consent) = consent
                        && !consent.allowed.ring()
                    {
                        return;
                    }
                    if let Err(no_longer) = still_fits(&found, &args) {
                        let _ = reply.send(Err(no_longer));
                        return;
                    }
                    run(engine, changes, &found, tool, &args, reply);
                }
                (true, None) => {
                    let _ = reply.send(Err(SurfaceError::new(
                        ErrorCode::ConsentDenied,
                        format!(
                            "the tool `{tool}` was not called: it asks the application's person \
                             first now, which it did not when the tools were listed. List the \
                             tools again, then call it"
                        ),
                    )));
                }
                (true, Some(Consent { wait_ms, .. }))
                    if let Some(live) = ljos_quick::mcp::consent_timeout(engine)
                        && live != wait_ms =>
                {
                    // The server stops waiting at the time it was told;
                    // the person would be given another. With no one
                    // consent `ask` refuses, so only a changed one is
                    // refused here.
                    let _ = reply.send(Err(SurfaceError::new(
                        ErrorCode::ConsentDenied,
                        format!(
                            "the tool `{tool}` was not called: its application's person has \
                             {live} ms to answer now, not the {wait_ms} ms it was listed with. \
                             List the tools again, then call it"
                        ),
                    )));
                }
                (true, Some(Consent { id, allowed, .. })) => {
                    // The yes is for this tool as it is when they are
                    // asked: one that takes its name while the person
                    // decides, or this one changed, is not what they
                    // allowed.
                    let asked = Asked {
                        object: found.object,
                        revision: found.revision,
                    };
                    let request = ljos_quick::mcp::Request {
                        id,
                        tool: &tool,
                        args: &args,
                        client: client.as_deref(),
                    };
                    let owned = (tool.clone(), args.clone());
                    let changes = changes.clone();
                    ljos_quick::mcp::ask(
                        engine,
                        request,
                        Box::new(move |engine, outcome| match (outcome, owned) {
                            (Ok(()), (tool, args)) => {
                                // A yes that came after the server stopped
                                // waiting runs nothing: nobody would be
                                // told what it did. The server can stop
                                // between a look at `reply` and the ring,
                                // so only a yes it heard runs the call.
                                if reply.is_closed() || !allowed.ring() {
                                    return false;
                                }
                                // Found again: the person may have taken
                                // long enough for it to change or go.
                                match asked_tool(engine, &tool, &asked, &args) {
                                    Ok(found) => run(engine, &changes, &found, tool, &args, reply),
                                    Err(not) => {
                                        let _ = reply.send(Err(not));
                                    }
                                }
                                true
                            }
                            (Err(why), (tool, _)) => reply
                                .send(Err(SurfaceError::new(
                                    ErrorCode::ConsentDenied,
                                    format!("the tool `{tool}` was not called: {why}"),
                                )))
                                .is_ok(),
                        }),
                    );
                }
            }
        }
        App::Read { uri } => {
            let Some(found) = ljos_quick::mcp::resources(engine)
                .into_iter()
                .find(|r| r.uri == uri)
            else {
                let _ = reply.send(Err(SurfaceError::not_found(format!(
                    "the application no longer offers the resource `{uri}`"
                ))));
                return;
            };
            ljos_quick::mcp::read(
                engine,
                found.object,
                Box::new(move |_, outcome| {
                    let _ = reply.send(match outcome {
                        Ok(text) => Ok(ToolReply::from(json!({})).with_text(text)),
                        Err(why) => Err(SurfaceError::new(
                            ErrorCode::AppFaulted,
                            format!("the resource `{uri}` could not be read: {why}"),
                        )),
                    });
                }),
            );
        }
        App::Withdraw { id } => {
            ljos_quick::mcp::withdraw(engine, id);
            let _ = reply.send(Ok(ToolReply::from(json!({}))));
        }
    }
    // A tool that answers at once, or awaits nothing but promises, is
    // answered now rather than on the next frame.
    engine.run_pending_calls();
}

/// The tool offered as `tool` now, or that it is gone.
fn found_tool(engine: &Engine, tool: &str) -> Result<ljos_quick::mcp::ToolEntry, SurfaceError> {
    ljos_quick::mcp::tools(engine)
        .into_iter()
        .find(|t| t.name == tool)
        .ok_or_else(|| {
            SurfaceError::not_found(format!(
                "the application no longer offers the tool `{tool}`"
            ))
        })
}

/// The tool a person was asked about, as they were shown it.
#[derive(Clone, Copy, Debug)]
struct Asked {
    object: ObjectId,
    revision: u64,
}

/// The tool `asked` as it is offered now, if it is still offered as
/// `tool`, `args` still fit it, and it has not changed since its person
/// was asked. Another tool that took its name is not it: the person
/// allowed that one, not whatever is called the same now. Nor is this one
/// once it runs something else or is offered as something else, even if
/// it changed back: an agent saw it go and come again, a tool nobody was
/// asked about.
fn asked_tool(
    engine: &Engine,
    tool: &str,
    asked: &Asked,
    args: &str,
) -> Result<ljos_quick::mcp::ToolEntry, SurfaceError> {
    let tools = ljos_quick::mcp::tools(engine);
    if let Some(found) = tools
        .iter()
        .find(|t| t.object == asked.object && t.name == tool)
    {
        // Before the change is refused: what it takes now is the more
        // use to an agent, which must call again either way.
        still_fits(found, args)?;
        if found.revision != asked.revision {
            return Err(SurfaceError::new(
                ErrorCode::ConsentDenied,
                format!(
                    "the tool `{tool}` was not called: it changed while its person was \
                     deciding. Call it again, so they are asked about it as it is now"
                ),
            ));
        }
        return Ok(found.clone());
    }
    if tools.iter().any(|t| t.name == tool) {
        return Err(SurfaceError::new(
            ErrorCode::ConsentDenied,
            format!(
                "the tool `{tool}` was not called: the one its person allowed went while they \
                 were asked, and another took its name. Call it again, so they are asked about \
                 that one"
            ),
        ));
    }
    Err(SurfaceError::not_found(format!(
        "the application no longer offers the tool `{tool}`"
    )))
}

/// Runs `found`'s call and answers `reply` when it settles. Its caller has
/// checked that `args` still fit it.
fn run(
    engine: &Engine,
    changes: &Arc<ChangeFeed>,
    found: &ljos_quick::mcp::ToolEntry,
    tool: String,
    args: &str,
    reply: oneshot::Sender<Answer>,
) {
    // From the tool found now, not the list last offered: a binding may
    // have changed its schemas since.
    let output = output_of(found);
    let changes = changes.clone();
    ljos_quick::mcp::call(
        engine,
        found.object,
        args,
        Box::new(move |_, outcome| {
            // Before the answer goes, as an act's: the call may settle
            // after a rest was reported, and a watch that follows it must
            // not be told of that rest as this call's.
            changes.stirred();
            let _ = reply.send(called(&tool, outcome, output.as_ref()));
        }),
    );
}

/// What a call gave, as the agent is told it.
fn called(
    tool: &str,
    outcome: ljos_quick::mcp::Outcome,
    output: Option<&Map<String, Value>>,
) -> Answer {
    let text = outcome.map_err(|why| {
        SurfaceError::new(
            ErrorCode::AppFaulted,
            format!("the tool `{tool}` failed: {why}"),
        )
    })?;
    let value: Value = serde_json::from_str(&text).map_err(|e| {
        SurfaceError::new(
            ErrorCode::AppFaulted,
            format!("the tool `{tool}` gave what is not JSON: {e}"),
        )
    })?;
    let value = match value {
        Value::Object(_) => value,
        other => json!({ "value": other }),
    };
    // The refusal names where the answer does not fit and never what it
    // holds there: what a tool gives may be what only the application was
    // to see, and the agent gets nothing of a refused answer.
    if let Some(schema) = output
        && let Err(e) = schema::validate_answer(schema, &value)
    {
        return Err(SurfaceError::new(
            ErrorCode::AppFaulted,
            format!("the tool `{tool}` gave what does not fit its outputSchema, {e}"),
        ));
    }
    Ok(ToolReply::from(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_that_is_not_an_object_is_told_as_its_value() {
        let reply = called("close", Ok("false".into()), None).unwrap();
        assert_eq!(reply.structured, json!({ "value": false }));
    }

    #[test]
    fn an_answer_that_does_not_fit_its_schema_is_the_applications_fault() {
        let schema = object(r#"{"type":"object","properties":{"n":{"type":"number"}}}"#).unwrap();
        let err = called("count", Ok(r#"{"n":"three"}"#.into()), Some(&schema)).unwrap_err();
        assert_eq!(err.code, ErrorCode::AppFaulted);
        assert!(err.message.contains("/n"), "{}", err.message);
        assert!(!err.message.contains("three"), "{}", err.message);
    }

    #[test]
    fn with_no_one_consent_there_is_no_time_for_a_person() {
        let offer = AppOffer::default();
        assert_eq!(offer.consent_bound(), None);
        offer.consent_ms.store(250, Ordering::Release);
        assert_eq!(offer.consent_bound(), Some(Duration::from_millis(250)));
    }

    // A script sees the number as a count, so it never goes to 0 or below
    // when the counter wraps.
    #[test]
    fn a_request_is_numbered_from_one_and_stays_positive() {
        let offer = AppOffer::default();
        assert_eq!(offer.next_request(), 1);
        assert_eq!(offer.next_request(), 2);
        offer
            .requests
            .store(i32::MAX.unsigned_abs() - 1, Ordering::Relaxed);
        assert_eq!(offer.next_request(), i32::MAX);
        assert_eq!(offer.next_request(), 1);
        offer.requests.store(u32::MAX, Ordering::Relaxed);
        assert!(offer.next_request() > 0);
        assert!(offer.next_request() > 0);
    }

    #[test]
    fn a_tool_asks_only_when_published_as_asking() {
        let offer = AppOffer::default();
        *offer.asking.write().unwrap() = Arc::from(vec!["send".to_string()]);
        assert!(offer.asks("send"));
        assert!(!offer.asks("count"));
    }

    #[test]
    fn a_failure_says_why() {
        let err = called("save", Err("the disk is full".into()), None).unwrap_err();
        assert_eq!(err.code, ErrorCode::AppFaulted);
        assert!(err.message.contains("the disk is full"));
    }

    // The answer is told as `called` gives it, so the schema it is held
    // to must be shaped the same way: a record of a union is no `{ value }`.
    #[test]
    fn an_answer_of_a_union_of_records_fits_the_schema_it_is_offered_with() {
        let union = object(
            r#"{"anyOf":[
                {"type":"object","properties":{"ok":{"const":true}},"required":["ok"]},
                {"type":"object","properties":{"why":{"type":"string"}},"required":["why"]}
            ]}"#,
        )
        .unwrap();
        let schema = schema::structured(union);
        let reply = called("save", Ok(r#"{"why":"full"}"#.into()), Some(&schema)).unwrap();
        assert_eq!(reply.structured, json!({"why": "full"}));
        let refused = called("save", Ok("true".into()), Some(&schema)).unwrap_err();
        assert_eq!(refused.code, ErrorCode::AppFaulted);
    }
}
