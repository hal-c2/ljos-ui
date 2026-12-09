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

use std::sync::{Arc, RwLock};

use ljos_engine::Engine;
use ljos_mcp_core::{AppTools, ErrorCode, ResourceDef, SurfaceError, ToolDef, ToolReply, schema};
use serde_json::{Map, Value, json};
use tokio::sync::oneshot;

use super::args::App;
use super::surface::Answer;

/// What the application offers, as the server's thread reads it.
#[derive(Debug, Default)]
pub(crate) struct AppOffer {
    pub(crate) tools: Arc<AppTools>,
    resources: RwLock<Arc<[ResourceDef]>>,
    /// The `Ljos.Mcp` table's generation published last, on the UI
    /// thread; `None` before the first look.
    seen: std::sync::Mutex<Option<u64>>,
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
        for tool in ljos_quick::mcp::tools(engine) {
            // The first of a name is the one called.
            if tools.iter().any(|t| t.name == tool.name) {
                continue;
            }
            let input = tool
                .input_schema
                .as_deref()
                .and_then(object)
                .unwrap_or_else(|| {
                    let mut any = Map::new();
                    any.insert("type".into(), json!("object"));
                    any
                });
            let output = tool.output_schema.as_deref().and_then(object).map(answer);
            tools.push(ToolDef::app(tool.name, tool.description, input, output));
        }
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

/// A schema of what a tool gives, as an object: MCP's structured content
/// is one, so what is not is told as `{ value }`.
fn answer(schema: Map<String, Value>) -> Map<String, Value> {
    if schema.get("type").and_then(Value::as_str) == Some("object") {
        return schema;
    }
    let wrapped = json!({
        "type": "object",
        "properties": { "value": Value::Object(schema) },
        "required": ["value"],
    });
    match wrapped {
        Value::Object(map) => map,
        _ => unreachable!("written as an object"),
    }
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

/// Answers `call` on the UI thread: now when it cannot start, else when
/// its promise settles.
pub(crate) fn answer_on_ui(
    engine: &Engine,
    offer: &AppOffer,
    call: App,
    reply: oneshot::Sender<Answer>,
) {
    match call {
        App::Call { tool, args } => {
            let Some(found) = ljos_quick::mcp::tools(engine)
                .into_iter()
                .find(|t| t.name == tool)
            else {
                let _ = reply.send(Err(SurfaceError::not_found(format!(
                    "the application no longer offers the tool `{tool}`"
                ))));
                return;
            };
            let output = offer
                .tools
                .current()
                .iter()
                .find(|d| d.name == tool)
                .and_then(|d| d.output_schema.clone());

            ljos_quick::mcp::call(
                engine,
                found.object,
                &args,
                Box::new(move |_, outcome| {
                    let _ = reply.send(called(&tool, outcome, output.as_deref()));
                }),
            );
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
    }
    // A tool that answers at once, or awaits nothing but promises, is
    // answered now rather than on the next frame.
    engine.run_pending_calls();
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
    if let Some(schema) = output
        && let Err(e) = schema::validate(schema, &value)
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
    }

    #[test]
    fn a_failure_says_why() {
        let err = called("save", Err("the disk is full".into()), None).unwrap_err();
        assert_eq!(err.code, ErrorCode::AppFaulted);
        assert!(err.message.contains("the disk is full"));
    }

    #[test]
    fn a_schema_of_a_value_is_wrapped_as_the_answer_is() {
        let wrapped = answer(object(r#"{"type":"boolean"}"#).unwrap());
        assert_eq!(
            Value::Object(wrapped),
            json!({"type":"object","properties":{"value":{"type":"boolean"}},"required":["value"]})
        );
    }
}
