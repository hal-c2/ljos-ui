//! Module `Ljos.Mcp` (docs/ARCHITECTURE.md §19.8): the tools and resources
//! an application offers agents itself.
//!
//! ```qml
//! import Ljos.Mcp
//! McpTool {
//!     name: "rename"
//!     description: "Gives the document a new title."
//!     call: (args: { title: string }): { title: string } => {
//!         doc.title = args.title
//!         return { title: doc.title }
//!     }
//! }
//! McpResource { uri: "document://title"; read: (): string => doc.title }
//! ```
//!
//! The types only say what there is. Serving it is the inspector's
//! (`ljos_dev`), which lists every live tool beside its own and runs a call
//! through [`call`] on the UI thread. Nothing here listens or polls: a tool
//! that is never called costs a row in a table, and the table's
//! [`generation`] is what tells the inspector it changed.
//!
//! Arguments and answers cross as JSON text. The inspector has checked the
//! arguments against the tool's schema before it calls, and a script parses
//! and writes JSON itself, so the crate needs no JSON of its own.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ljos_engine::{
    Cx, Engine, EngineError, LjosObject, LogLevel, ObjectId, PropIndex, QtObject, SignalIndex,
    Value, ljos_impl,
};
use rustc_hash::FxHashMap;

/// `McpTool` (Ljos.Mcp): one tool an agent may call.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.Mcp", name = "McpTool", extends = QtObject)]
pub struct McpTool {
    #[ljos(base)]
    pub object: QtObject,
    /// What an agent calls it by. A tool with no name is not offered, nor
    /// is one named like a tool of the inspector's.
    #[ljos(notify)]
    pub name: String,
    /// What it does, for the agent that chooses it; cut at 300 characters.
    #[ljos(notify)]
    pub description: String,
    /// A JSON Schema of the arguments, an object. In Ljós's dialect the
    /// compiler writes it from the type of `call`'s argument; written by
    /// hand, it is used as written. Without one the tool takes any object.
    #[ljos(notify, rename = "inputSchema")]
    pub input_schema: Value,
    /// A JSON Schema of what `call` gives, written as `inputSchema` is.
    /// Without one the tool says nothing of its answer.
    #[ljos(notify, rename = "outputSchema")]
    pub output_schema: Value,
    /// The work: a function of the arguments that gives the answer or a
    /// promise of it. What it throws or rejects with refuses the call.
    #[ljos(notify)]
    pub call: Value,
}

/// `McpResource` (Ljos.Mcp): something an agent may read.
#[derive(Debug, LjosObject)]
#[ljos(module = "Ljos.Mcp", name = "McpResource", extends = QtObject)]
pub struct McpResource {
    #[ljos(base)]
    pub object: QtObject,
    /// Where an agent reads it: `document://title`. One with no URI is not
    /// offered.
    #[ljos(notify)]
    pub uri: String,
    #[ljos(notify)]
    pub name: String,
    #[ljos(notify)]
    pub description: String,
    #[ljos(notify, rename = "mimeType")]
    pub mime_type: String,
    /// Gives what an agent reads, or a promise of it: a string as it is,
    /// anything else as JSON.
    #[ljos(notify)]
    pub read: Value,
}

impl Default for McpResource {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            uri: String::new(),
            name: String::new(),
            description: String::new(),
            mime_type: "text/plain".into(),
            read: Value::Undefined,
        }
    }
}

/// The native end of a call's promise: one per engine, made with the first
/// call.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "McpHelper", uncreatable)]
pub struct McpHelper {}

#[ljos_impl]
impl McpHelper {
    /// Call `number` is over: `outcome` is the JSON of its answer when
    /// `ok`, else why it failed.
    #[ljos(invokable)]
    fn settle(cx: &Cx, number: i32, ok: bool, outcome: Value) {
        settle(cx.engine, number, ok, text(&outcome));
    }
}

#[ljos_impl]
impl McpTool {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        let table = Table::of(e);
        table.tools.borrow_mut().push(me);
        table.changed();
        for prop in [
            McpTool::NAME.index,
            McpTool::DESCRIPTION.index,
            McpTool::INPUT_SCHEMA.index,
            McpTool::OUTPUT_SCHEMA.index,
        ] {
            watch(e, me, prop)?;
        }
        e.connect(me, SignalIndex::DESTROYED, move |e, _| {
            let table = Table::of(e);
            table.tools.borrow_mut().retain(|&t| t != me);
            table.changed();
            // A call the tool was running has nobody to answer it now.
            let gone: Vec<i32> = table
                .pending
                .borrow()
                .iter()
                .filter(|(_, p)| p.owner == me)
                .map(|(&n, _)| n)
                .collect();
            for number in gone {
                settle(
                    e,
                    number,
                    false,
                    "the tool went away before it answered".into(),
                );
            }
        })?;
        Ok(())
    }
}

#[ljos_impl]
impl McpResource {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        let table = Table::of(e);
        table.resources.borrow_mut().push(me);
        table.changed();
        for prop in [
            McpResource::URI.index,
            McpResource::NAME.index,
            McpResource::DESCRIPTION.index,
            McpResource::MIME_TYPE.index,
        ] {
            watch(e, me, prop)?;
        }
        e.connect(me, SignalIndex::DESTROYED, move |e, _| {
            let table = Table::of(e);
            table.resources.borrow_mut().retain(|&r| r != me);
            table.changed();
            let gone: Vec<i32> = table
                .pending
                .borrow()
                .iter()
                .filter(|(_, p)| p.owner == me)
                .map(|(&n, _)| n)
                .collect();
            for number in gone {
                settle(
                    e,
                    number,
                    false,
                    "the resource went away before it was read".into(),
                );
            }
        })?;
        Ok(())
    }
}

/// What a tool or resource says of itself changing is a change of what is
/// offered.
fn watch(e: &Engine, me: ObjectId, prop: PropIndex) -> Result<(), EngineError> {
    e.watch(me, prop, |e, _| Table::of(e).changed())?;
    Ok(())
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.as_str().to_owned(),
        _ => String::new(),
    }
}

/// What a call gives: the JSON of its answer, or why it failed.
pub type Outcome = Result<String, String>;

/// Told once, when the call is over.
pub type Done = Box<dyn FnOnce(&Engine, Outcome)>;

struct Pending {
    /// The tool or resource whose call it is: its going fails the call.
    owner: ObjectId,
    done: Done,
}

struct Driver {
    call: Value,
    read: Value,
    json: Value,
}

/// The live tools and resources, in the order they completed, and the
/// calls in progress. Per engine.
#[derive(Default)]
struct Table {
    tools: RefCell<Vec<ObjectId>>,
    resources: RefCell<Vec<ObjectId>>,
    generation: Cell<u64>,
    driver: RefCell<Option<Rc<Driver>>>,
    next: Cell<i32>,
    pending: RefCell<FxHashMap<i32, Pending>>,
}

impl Table {
    fn of(e: &Engine) -> Rc<Self> {
        e.extension::<Self>()
    }

    fn changed(&self) {
        self.generation.set(self.generation.get().wrapping_add(1));
    }

    fn number(&self) -> i32 {
        let n = self.next.get().wrapping_add(1);
        self.next.set(n);
        n
    }

    fn driver(&self, e: &Engine) -> Result<Rc<Driver>, String> {
        if let Some(d) = self.driver.borrow().as_ref() {
            return Ok(d.clone());
        }
        let helper = e
            .create_native_incomplete(McpHelper {}, None)
            .map_err(|err| err.to_string())?;
        let made = e.eval_js(DRIVER).and_then(|install| {
            e.try_call_js(&install, &[Value::Object(helper)])
                .map_err(|err| EngineError::Invoke(err.to_string()))
        });
        let made = match made {
            Ok(made) => made,
            Err(err) => {
                // A helper no driver holds would only be left over.
                e.destroy_now(helper);
                return Err(err.to_string());
            }
        };
        let member = |name| {
            e.js_member(&made, name)
                .ok_or_else(|| format!("the driver of Ljos.Mcp has no `{name}`"))
        };
        let driver = Rc::new(Driver {
            call: member("call")?,
            read: member("read")?,
            json: member("json")?,
        });
        *self.driver.borrow_mut() = Some(driver.clone());
        Ok(driver)
    }

    /// The JSON text of a schema property; `None` when it is unset.
    fn schema(&self, e: &Engine, value: Value) -> Option<String> {
        match &value {
            Value::Undefined | Value::Null => return None,
            // JSON text already, as the compiler writes it: stringified
            // again it would be one string.
            Value::String(s) => {
                let s = s.as_str().trim();
                return (!s.is_empty()).then(|| s.to_owned());
            }
            _ => {}
        }
        let driver = self.driver(e).ok()?;
        match e.try_call_js(&driver.json, &[value]) {
            Ok(Value::String(s)) if !s.as_str().is_empty() => Some(s.as_str().to_owned()),
            _ => None,
        }
    }
}

/// A count that moves whenever a tool or resource comes, goes or changes
/// what it says of itself. Compare it with the last one seen to know
/// whether [`tools`] and [`resources`] are worth reading again.
pub fn generation(e: &Engine) -> u64 {
    Table::of(e).generation.get()
}

/// A tool as an agent is offered it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolEntry {
    pub object: ObjectId,
    pub name: String,
    pub description: String,
    /// The JSON of `inputSchema`; `None` when it has none.
    pub input_schema: Option<String>,
    pub output_schema: Option<String>,
}

/// A resource as an agent is offered it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceEntry {
    pub object: ObjectId,
    pub uri: String,
    pub name: String,
    pub description: String,
    pub mime_type: String,
}

/// Every live tool with a name, by name.
///
/// DECISION: by name, not as written: objects complete last first, so
/// the order they were made in is not one an agent could count on.
pub fn tools(e: &Engine) -> Vec<ToolEntry> {
    let table = Table::of(e);
    let live: Vec<ObjectId> = table.tools.borrow().clone();
    let mut tools: Vec<ToolEntry> = e.untrack(|| {
        live.into_iter()
            .filter(|&t| e.is_alive(t))
            .filter_map(|t| {
                let name = e.get(t, McpTool::NAME).unwrap_or_default();
                if name.is_empty() {
                    return None;
                }
                Some(ToolEntry {
                    object: t,
                    name,
                    description: e.get(t, McpTool::DESCRIPTION).unwrap_or_default(),
                    input_schema: table.schema(e, e.read(t, McpTool::INPUT_SCHEMA.index)),
                    output_schema: table.schema(e, e.read(t, McpTool::OUTPUT_SCHEMA.index)),
                })
            })
            .collect()
    });
    tools.sort_by(|a, b| a.name.cmp(&b.name));
    tools
}

/// Every live resource with a URI, by URI (as [`tools`]).
pub fn resources(e: &Engine) -> Vec<ResourceEntry> {
    let live: Vec<ObjectId> = Table::of(e).resources.borrow().clone();
    let mut resources: Vec<ResourceEntry> = e.untrack(|| {
        live.into_iter()
            .filter(|&r| e.is_alive(r))
            .filter_map(|r| {
                let uri = e.get(r, McpResource::URI).unwrap_or_default();
                if uri.is_empty() {
                    return None;
                }
                Some(ResourceEntry {
                    object: r,
                    uri,
                    name: e.get(r, McpResource::NAME).unwrap_or_default(),
                    description: e.get(r, McpResource::DESCRIPTION).unwrap_or_default(),
                    mime_type: e.get(r, McpResource::MIME_TYPE).unwrap_or_default(),
                })
            })
            .collect()
    });
    resources.sort_by(|a, b| a.uri.cmp(&b.uri));
    resources
}

/// Calls `tool` with the arguments `args` (a JSON object), and tells `done`
/// the JSON of what it gave, or why it failed. `done` is told once: now, if
/// the call could not start, else from the job that settles its promise,
/// which the engine runs with its other promise jobs.
pub fn call(e: &Engine, tool: ObjectId, args: &str, done: Done) {
    let function = e.untrack(|| e.read(tool, McpTool::CALL.index));
    start(e, tool, done, |driver, number| {
        e.try_call_js(
            &driver.call,
            &[Value::from(number), function, Value::from(args)],
        )
    });
}

/// Reads `resource`, and tells `done` its text (a string as it is, anything
/// else as JSON), or why it could not be read. As [`call`].
pub fn read(e: &Engine, resource: ObjectId, done: Done) {
    let function = e.untrack(|| e.read(resource, McpResource::READ.index));
    start(e, resource, done, |driver, number| {
        e.try_call_js(&driver.read, &[Value::from(number), function])
    });
}

fn start(
    e: &Engine,
    owner: ObjectId,
    done: Done,
    run: impl FnOnce(&Driver, i32) -> Result<Value, ljos_engine::JsError>,
) {
    if !e.is_alive(owner) {
        done(e, Err("it is gone".into()));
        return;
    }
    let table = Table::of(e);
    let driver = match table.driver(e) {
        Ok(driver) => driver,
        Err(why) => {
            done(e, Err(why));
            return;
        }
    };
    let number = table.number();
    table
        .pending
        .borrow_mut()
        .insert(number, Pending { owner, done });
    if let Err(err) = run(&driver, number) {
        settle(e, number, false, err.to_string());
    }
}

fn settle(e: &Engine, number: i32, ok: bool, outcome: String) {
    let Some(pending) = Table::of(e).pending.borrow_mut().remove(&number) else {
        // Failed already, as its tool went.
        return;
    };
    if !ok {
        e.log(
            LogLevel::Warning,
            "ljos.mcp",
            format!("an agent's call failed: {outcome}"),
        );
    }
    (pending.done)(e, if ok { Ok(outcome) } else { Err(outcome) });
}

/// The JS end. `call` parses the arguments and calls the tool's function in
/// a microtask, so a function that throws at once fails as one that
/// rejects does; `read` does the same with no arguments; `json` writes a
/// schema. An answer is written as JSON here, where a script's values are.
const DRIVER: &str = r#"(function (helper) {
  "use strict";
  const json = (value) => {
    try {
      const text = JSON.stringify(value);
      return text === undefined ? "" : text;
    } catch (error) {
      return "";
    }
  };
  // What was thrown, as text. Reading it can throw too (a getter, a
  // `toString` that throws, a Symbol), and then the call would never be
  // answered, so that is caught here.
  const why = (error) => {
    try {
      if (error !== null && typeof error === "object" && "message" in error) return String(error.message);
      return String(error);
    } catch (_) {
      return "it threw what cannot be read as text";
    }
  };
  const answer = (number, value, asText) => {
    if (asText && typeof value === "string") return helper.settle(number, true, value);
    if (value === undefined) return helper.settle(number, true, "null");
    const text = json(value);
    if (text === "") return helper.settle(number, false, "what it gave cannot be written as JSON");
    return helper.settle(number, true, text);
  };
  const run = (number, fn, given, asText) => {
    Promise.resolve().then(() => {
      if (typeof fn !== "function") throw new TypeError("it has no function to call");
      return fn(...given);
    }).then(
      (value) => answer(number, value, asText),
      (error) => helper.settle(number, false, why(error)),
    );
  };
  const call = (number, fn, args) => run(number, fn, [JSON.parse(args)], false);
  const read = (number, fn) => run(number, fn, [], true);
  return { call, read, json };
})"#;

/// Registers module `Ljos.Mcp`.
pub(crate) fn register(engine: &Engine) {
    engine.register_module(ljos_engine::module!(
        "Ljos.Mcp" 1.0 => [McpTool, McpResource]
    ));
}
