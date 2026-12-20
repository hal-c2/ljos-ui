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
//! McpTool {
//!     name: "send"; asks: true
//!     description: "Sends the document to its reviewers."
//!     call: (args: {}): boolean => mail.send(doc)
//! }
//! McpConsent { ask: (request: { tool: string }): Promise<boolean> => dialog.open(request) }
//! ```
//!
//! A tool that `asks` runs only once the person has allowed it: the
//! application's one [`McpConsent`] is given the request and gives `true`
//! for yes, at once or as a promise; anything else is no. The inspector
//! waits for that answer as long as the consent's `timeout` says, then
//! [`withdraw`]s the request, which the consent hears as `withdrawn`. An
//! answer that comes after the inspector stopped waiting does nothing, and
//! the consent hears `withdrawn` for it too.
//!
//! The yes is for the tool as the person was asked about it. One whose
//! `call`, or anything it is listed with, changed while they decided (even
//! back again) is not run: the inspector refuses the call, so that the
//! agent calls again and the person is asked about the tool as it is now.
//! [`ToolEntry::revision`] is what tells the two apart.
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
    /// Whether the person is asked before each call, through the
    /// application's [`McpConsent`]. A tool that sends, deletes or spends
    /// asks; one that only reads need not.
    #[ljos(notify)]
    pub asks: bool,
}

/// `McpConsent` (Ljos.Mcp): how the application asks its person whether
/// an agent may make a call of a tool that `asks`. One per application:
/// with none, or with more than one, such a call is refused.
#[derive(Debug, LjosObject)]
#[ljos(module = "Ljos.Mcp", name = "McpConsent", extends = QtObject)]
pub struct McpConsent {
    #[ljos(base)]
    pub object: QtObject,
    /// Asks the person: a function of the request (`id`, `tool`,
    /// `arguments`, and `client`, the name the agent gave itself, left out
    /// when it gave none)
    /// that gives `true` to allow the call, or a promise of it. Anything
    /// else, a throw or a rejection among it, refuses the call.
    #[ljos(notify)]
    pub ask: Value,
    /// How long the person has to answer, in milliseconds, from 1 to
    /// 600000 (ten minutes); 60000 when not said. A call not answered by
    /// then is refused and withdrawn.
    #[ljos(notify)]
    pub timeout: i32,
}

impl Default for McpConsent {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            ask: Value::Undefined,
            timeout: DEFAULT_CONSENT_MS as i32,
        }
    }
}

/// How long a person has to answer when the consent does not say.
pub const DEFAULT_CONSENT_MS: u32 = 60_000;
/// The longest a person may be given: an agent's call that waits longer
/// than this is one its client has long given up on.
pub const MAX_CONSENT_MS: u32 = 600_000;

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
        table.revise(me);
        table.changed();
        for prop in [
            McpTool::NAME.index,
            McpTool::DESCRIPTION.index,
            McpTool::INPUT_SCHEMA.index,
            McpTool::OUTPUT_SCHEMA.index,
            McpTool::ASKS.index,
        ] {
            e.watch(me, prop, move |e, _| {
                let table = Table::of(e);
                table.revise(me);
                table.changed();
            })?;
        }
        // What it runs is not listed, so the listing stays as it is; but a
        // person who allowed the old work did not allow the new.
        e.watch(me, McpTool::CALL.index, move |e, _| Table::of(e).revise(me))?;
        e.connect(me, SignalIndex::DESTROYED, move |e, _| {
            let table = Table::of(e);
            table.tools.borrow_mut().retain(|&t| t != me);
            table.revisions.borrow_mut().remove(&me);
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
impl McpConsent {
    /// The request numbered `request` is no longer waited for: its time ran
    /// out or its agent went. Whatever is asking the person can stop. Also
    /// told after an answer that came too late to be heard, which did
    /// nothing.
    #[ljos(signal)]
    fn withdrawn(request: i32);

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        let table = Table::of(e);
        table.consents.borrow_mut().push(me);
        table.changed();
        watch(e, me, McpConsent::TIMEOUT.index)?;
        e.connect(me, SignalIndex::DESTROYED, move |e, _| {
            let table = Table::of(e);
            table.consents.borrow_mut().retain(|&c| c != me);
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
                    "the McpConsent went away before the person answered".into(),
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

/// Told once, when the person allowed a call (`Ok`) or why they did not.
/// It gives whether the answer was heard: `false` when nobody waits for it
/// any more, which [`ask`] tells the consent as `withdrawn`.
pub type Asked = Box<dyn FnOnce(&Engine, Result<(), String>) -> bool>;

struct Pending {
    /// The tool, resource or consent whose call it is: its going fails
    /// the call.
    owner: ObjectId,
    /// The request a consent is being asked about, which [`withdraw`]
    /// finds it by.
    asking: Option<i32>,
    done: Done,
}

struct Driver {
    call: Value,
    read: Value,
    ask: Value,
    json: Value,
}

/// The live tools and resources, in the order they completed, and the
/// calls in progress. Per engine.
#[derive(Default)]
struct Table {
    tools: RefCell<Vec<ObjectId>>,
    resources: RefCell<Vec<ObjectId>>,
    consents: RefCell<Vec<ObjectId>>,
    generation: Cell<u64>,
    /// Each live tool's [`ToolEntry::revision`].
    revisions: RefCell<FxHashMap<ObjectId, u64>>,
    /// The last revision given, of any tool: one count for all, so a tool
    /// made where one went (in the same slot) never takes up its number.
    revised: Cell<u64>,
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

    /// `tool` is not what it was: what it runs or how it is offered
    /// changed, or it was just made.
    fn revise(&self, tool: ObjectId) {
        let n = self.revised.get().wrapping_add(1);
        self.revised.set(n);
        self.revisions.borrow_mut().insert(tool, n);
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
            ask: member("ask")?,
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
    /// Whether the person is asked before each call.
    pub asks: bool,
    /// Moves whenever the tool changes what it runs (`call`) or how it is
    /// offered (any of the above), even when it changes back. Equal for
    /// the same object only if it is the tool a person was asked about,
    /// as it was then.
    pub revision: u64,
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
                    asks: e.get(t, McpTool::ASKS).unwrap_or_default(),
                    revision: table
                        .revisions
                        .borrow()
                        .get(&t)
                        .copied()
                        .unwrap_or_default(),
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

/// The application's one live consent; why there is none to ask when
/// there is not exactly one.
fn consent(e: &Engine) -> Result<ObjectId, String> {
    let live: Vec<ObjectId> = Table::of(e)
        .consents
        .borrow()
        .iter()
        .copied()
        .filter(|&c| e.is_alive(c))
        .collect();
    match live[..] {
        [one] => Ok(one),
        [] => Err("the application has no McpConsent to ask its person through".into()),
        // DECISION: refused rather than one chosen: which of two dialogs
        // a person sees is not the inspector's to guess.
        _ => Err(format!(
            "the application has more than one McpConsent ({}), so it is not known which \
             asks its person",
            live.len()
        )),
    }
}

/// How long the person has to answer a request, in milliseconds: the one
/// consent's `timeout` within 1 to [`MAX_CONSENT_MS`]. `None` when there is
/// not exactly one consent, as then a request is refused at once.
pub fn consent_timeout(e: &Engine) -> Option<u32> {
    let one = consent(e).ok()?;
    let ms = e.untrack(|| e.get(one, McpConsent::TIMEOUT).unwrap_or_default());
    Some(u32::try_from(ms).unwrap_or(1).clamp(1, MAX_CONSENT_MS))
}

/// What a person is asked about.
#[derive(Clone, Debug)]
pub struct Request<'a> {
    /// The request's number, which [`withdraw`] names it by.
    pub id: i32,
    pub tool: &'a str,
    /// The JSON of the arguments, an object.
    pub args: &'a str,
    /// The name the agent gave itself.
    pub client: Option<&'a str>,
}

/// Asks the person, through the application's consent, whether `request`
/// may run, and tells `done` `Ok` when they allowed it, else why not. As
/// [`call`], `done` is told once: now when there is no consent to ask,
/// else when its answer settles, the consent goes, or the request is
/// [`withdraw`]n.
///
/// An answer the person gave that `done` did not hear (the inspector
/// stopped waiting just before) is told to the consent as `withdrawn`, as
/// one that came after [`withdraw`] would have been: either way the person
/// learns their answer did nothing.
pub fn ask(e: &Engine, request: Request<'_>, done: Asked) {
    let consent = match consent(e) {
        Ok(one) => one,
        Err(why) => {
            done(e, Err(why));
            return;
        }
    };
    let function = e.untrack(|| e.read(consent, McpConsent::ASK.index));
    let id = request.id;
    let allowed: Done = Box::new(move |e, outcome| {
        // Only an answer is the person's: a withdrawal or a fault settles
        // the request with an error, and a withdrawal has told them.
        let answered = outcome.is_ok();
        let heard = done(
            e,
            match outcome {
                // DECISION: only `true` allows: a dialog that answers
                // with something else did not say yes.
                Ok(text) if text.trim() == "true" => Ok(()),
                Ok(_) => Err("the application's person did not allow it".into()),
                Err(why) => Err(format!(
                    "the application's person could not be asked: {why}"
                )),
            },
        );
        if answered && !heard {
            tell_withdrawn(e, consent, id);
        }
    });
    // Ljós's dialect has no `null`: a name the agent did not give is left
    // out, so `client?: string` types it.
    let client = request.client.map_or(Value::Undefined, Value::from);
    start(e, consent, Some(request.id), allowed, |driver, number| {
        e.try_call_js(
            &driver.ask,
            &[
                Value::from(number),
                function,
                Value::Int(request.id),
                Value::from(request.tool),
                Value::from(request.args),
                client,
            ],
        )
    });
}

/// Stops waiting for the person's answer to the request numbered `id`: the
/// call is refused, and the consent hears `withdrawn(id)`. A request
/// already answered is left as it is.
pub fn withdraw(e: &Engine, id: i32) {
    let table = Table::of(e);
    let found = table
        .pending
        .borrow()
        .iter()
        .find(|(_, p)| p.asking == Some(id))
        .map(|(&n, p)| (n, p.owner));
    let Some((number, consent)) = found else {
        return;
    };
    settle(e, number, false, "the request was withdrawn".into());
    tell_withdrawn(e, consent, id);
}

/// The consent hears that its request `id` is no longer waited for.
fn tell_withdrawn(e: &Engine, consent: ObjectId, id: i32) {
    if e.is_alive(consent)
        && let Err(err) = McpConsent::emit_withdrawn(&Cx::new(e, consent), id)
    {
        e.log(
            LogLevel::Warning,
            "ljos.mcp",
            format!("an McpConsent could not be told a request was withdrawn: {err}"),
        );
    }
}

/// Calls `tool` with the arguments `args` (a JSON object), and tells `done`
/// the JSON of what it gave, or why it failed. `done` is told once: now, if
/// the call could not start, else from the job that settles its promise,
/// which the engine runs with its other promise jobs.
pub fn call(e: &Engine, tool: ObjectId, args: &str, done: Done) {
    let function = e.untrack(|| e.read(tool, McpTool::CALL.index));
    start(e, tool, None, done, |driver, number| {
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
    start(e, resource, None, done, |driver, number| {
        e.try_call_js(&driver.read, &[Value::from(number), function])
    });
}

fn start(
    e: &Engine,
    owner: ObjectId,
    asking: Option<i32>,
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
    table.pending.borrow_mut().insert(
        number,
        Pending {
            owner,
            asking,
            done,
        },
    );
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
/// rejects does; `read` does the same with no arguments; `ask` gives a
/// consent the request as one object; `json` writes a schema. An answer is written as JSON here, where a script's values are.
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
  const run = (number, fn, given, settled) => {
    Promise.resolve().then(() => {
      if (typeof fn !== "function") throw new TypeError("it has no function to call");
      return fn(...given);
    }).then(
      (value) => settled(number, value),
      (error) => helper.settle(number, false, why(error)),
    );
  };
  const call = (number, fn, args) =>
    run(number, fn, [JSON.parse(args)], (n, value) => answer(n, value, false));
  const read = (number, fn) => run(number, fn, [], (n, value) => answer(n, value, true));
  // Only `true` itself allows: an object that writes itself as `true`
  // (a `toJSON`, a `new Boolean(true)`) did not say yes.
  const ask = (number, fn, id, tool, args, client) =>
    run(number, fn, [{ id, tool, arguments: JSON.parse(args), ...(client === undefined ? {} : { client }) }], (n, value) =>
      helper.settle(n, true, value === true ? "true" : "false"));
  return { call, read, ask, json };
})"#;

/// Registers module `Ljos.Mcp`.
pub(crate) fn register(engine: &Engine) {
    engine.register_module(ljos_engine::module!(
        "Ljos.Mcp" 1.0 => [McpTool, McpResource, McpConsent]
    ));
}
