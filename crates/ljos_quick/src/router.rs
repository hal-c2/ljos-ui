//! `Router`, `Route`, `Outlet` and `Link` (Ljos): a tree of routes
//! declared in QML, whose logic (typed parameters and search, loaders,
//! guards, redirects) is the application's TypeScript (ARCHITECTURE.md
//! §10.4). Qt has no such types.
//!
//! Matching, locations, history and links from outside are
//! [`ljos_route`]'s, pure Rust that ljos-web shares; this file runs them
//! on the engine:
//!
//! 1. A navigation reads its location and matches it against the route
//!    tree as it is now (the tree is read again each time, so a reload
//!    that changed it needs nothing more).
//! 2. Each matched route's `parseParams` makes the parameters what the
//!    page wants, and its `validateSearch` the search; a throw refuses the
//!    location and the router stays where it was, saying why in `error`.
//! 3. `beforeLoad`, outermost first, may give a location to go to instead
//!    (eight redirects at most).
//! 4. `load` gives each route its data. When one gives a promise the
//!    router stays where it was with `loading` true until all have
//!    settled; a newer navigation drops what an older one waits on.
//!    Nothing polls: a pending loader costs nothing until its promise
//!    settles, as a `Task`'s run.
//! 5. The location goes into the history and the pages are shown: the
//!    outermost route's in the router, each one below in the `Outlet` of
//!    the page above. A page shown for the same route as before is kept,
//!    its required properties, or what it finds in its context, written
//!    again. A page that cannot be made refuses the location: the router
//!    shows where it was, with the history it had.
//!
//! The system's Back goes back through the history: the router has a
//! `Back` of its own, made as it completes, so a page's or a popup's own
//! `Back`, made later, comes first. A link the system opens the
//! application at goes to the first router whose `scheme` or `hosts`
//! take it ([`deliver_url`]); links that come before there is a router
//! wait, in order, for the first one. An application that handles links
//! in its own code sees each first ([`set_link_handler`]).
//!
//! Pinned by `features/navigation/router*.feature` and
//! `features/navigation/links-to-the-application.feature`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use ljos_a11y::Role;
use ljos_engine::{
    Cx, Engine, EngineError, JsError, LjosList, LjosObject, LjosType, LogLevel, MetaRef,
    ObjectFlags, ObjectId, PropIndex, PropertyFlags, Provenance, QtObject, Value, WriteKind,
    ljos_impl,
};
use ljos_route::{History, Location, Pattern, RouteId, Table};
use rustc_hash::FxHashMap;

use crate::accessible::{Accessible, AccessibleAttached, register_accessible_defaults};
use crate::back::Back;
use crate::input::MouseArea;
use crate::item::{Item, is_item, is_unset};
use crate::tree;

/// Redirects one navigation may go through before it is refused.
const MAX_REDIRECTS: u8 = 8;

/// `Router` (Ljos).
#[derive(Debug, LjosObject)]
#[ljos(module = "Ljos", name = "Router", extends = Item, default = "routes")]
pub struct Router {
    #[ljos(base)]
    pub item: Item,
    /// The routes at the top of the tree. What else is declared in the
    /// router is its own, as in any item.
    #[ljos(list, append = router_append, holds = "Route", takes_any)]
    pub routes: LjosList,
    /// Where the router starts, unless the application was opened at a
    /// link it takes.
    #[ljos(notify)]
    pub initial: String,
    /// The URL scheme whose links are the router's: `demo` takes
    /// `demo://users/42`.
    #[ljos(notify)]
    pub scheme: String,
    /// The hosts whose https links are the router's.
    #[ljos(notify)]
    pub hosts: Vec<String>,
    /// Where it is: the path, its search and hash.
    #[ljos(notify, readonly)]
    pub location: String,
    /// The location's path.
    #[ljos(notify, readonly)]
    pub path: String,
    /// The path of the route it shows, from the root: `/users/:id`.
    #[ljos(notify, readonly)]
    pub pattern: String,
    /// The parameters of the path, as the routes' `parseParams` made them.
    #[ljos(notify, readonly)]
    pub params: Value,
    /// The search, as the routes' `validateSearch` made it.
    #[ljos(notify, readonly)]
    pub search: Value,
    /// A navigation waits for its loaders; the router shows where it was.
    #[ljos(notify, readonly)]
    pub loading: bool,
    /// Why the last navigation was refused; empty when it was not.
    #[ljos(notify, readonly)]
    pub error: String,
    /// Whether there is a location to go back to.
    #[ljos(notify, readonly)]
    pub can_go_back: bool,
    /// How far a back swipe has come, from 0 to 1; 0 when there is none.
    #[ljos(notify, readonly)]
    pub back_progress: f64,
    /// When it was made: links from outside try routers in this order.
    #[ljos(skip)]
    made: u64,
}

fn next_made() -> u64 {
    static MADE: AtomicU64 = AtomicU64::new(0);
    MADE.fetch_add(1, Ordering::Relaxed)
}

impl Default for Router {
    fn default() -> Self {
        Self {
            item: Item::default(),
            routes: LjosList::default(),
            initial: "/".into(),
            scheme: String::new(),
            hosts: Vec::new(),
            location: String::new(),
            path: String::new(),
            pattern: String::new(),
            params: Value::map(Vec::<(&str, Value)>::new()),
            search: Value::map(Vec::<(&str, Value)>::new()),
            loading: false,
            error: String::new(),
            can_go_back: false,
            back_progress: 0.0,
            made: next_made(),
        }
    }
}

#[ljos_impl]
impl Router {
    /// The router showed a new location.
    #[ljos(signal)]
    fn navigated();

    /// Goes to `to`: a location (`/users/7?tab=posts`), or a route's path
    /// filled from `options.params` (`/users/:id`). `options.search`
    /// gives the search as an object, `options.replace` puts the location
    /// where the one it is at was instead of after it.
    #[ljos(invokable)]
    fn navigate(cx: &Cx, to: Value, options: Value) {
        let (e, me) = (cx.engine, cx.this);
        let to = text(e, &to);
        let replace = member(e, &options, "replace").is_some_and(|v| v.to_boolean());
        match resolve(e, &to, &options) {
            Ok(location) => {
                let how = if replace { How::Replace } else { How::Push };
                go(e, me, &location, how);
            }
            Err(why) => refuse(e, me, &why),
        }
    }

    /// Goes back one location; false at the first.
    #[ljos(invokable)]
    fn back(cx: &Cx) -> bool {
        go_back(cx.engine, cx.this)
    }

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        let made = e.with(me, |r: &Router| r.made)?;
        let routers = Routers::of(e);
        {
            let mut all = routers.all.borrow_mut();
            // A reload makes new routers and drops the old: what the old
            // kept goes with them rather than piling up reload by reload.
            all.retain(|(_, o)| e.is_alive(*o));
            let at = all.partition_point(|(m, _)| *m < made);
            all.insert(at, (made, me));
        }
        {
            let mut states = routers.states.borrow_mut();
            states.retain(|o, _| e.is_alive(*o));
            states.entry(me).or_default();
        }
        make_back(e, me)?;
        // The links that waited for a router are the first one's to take
        // or turn down: it starts at the first it takes and goes on
        // through the rest, so Back goes back through them.
        let waited = std::mem::take(&mut *routers.pending_urls.borrow_mut());
        let mut taken = Vec::with_capacity(waited.len());
        for url in waited {
            match link_location(e, me, &url) {
                Some(l) => taken.push(l),
                None => e.log(
                    LogLevel::Warning,
                    "ljos.router",
                    format!("no router takes {url}"),
                ),
            }
        }
        let mut taken = taken.into_iter();
        let start = match taken.next() {
            Some(l) => l,
            None => {
                let initial = e.untrack(|| e.get(me, Router::INITIAL))?;
                if initial.is_empty() {
                    "/".into()
                } else {
                    initial
                }
            }
        };
        go(e, me, &start, How::Push);
        for l in taken {
            go(e, me, &l, How::Push);
        }
        Ok(())
    }
}

/// `Route` (Ljos).
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos", name = "Route", extends = QtObject, default = "routes")]
pub struct Route {
    #[ljos(base)]
    pub object: QtObject,
    /// Its part of the path, below its parent's: `/users`, `:id`, `*`, or
    /// empty for what its parent shows alone.
    #[ljos(notify)]
    pub path: String,
    /// What is shown for it.
    #[ljos(notify, object = "Component")]
    pub component: Option<ObjectId>,
    /// `(ctx: { params, search, location }) => data | Promise<data>`: the
    /// page's `loaderData`, before it shows.
    #[ljos(notify)]
    pub load: Value,
    /// `(ctx: { params, search, location }) => string | undefined`: a
    /// location to go to instead.
    #[ljos(notify)]
    pub before_load: Value,
    /// `(raw: Record<string, string>) => params`: the parameters as the
    /// page wants them; throws to refuse them.
    #[ljos(notify)]
    pub parse_params: Value,
    /// `(raw: Record<string, string>) => search`: the search as the page
    /// wants it; throws to refuse it.
    #[ljos(notify)]
    pub validate_search: Value,
    /// The routes below it: it is their layout.
    #[ljos(list, holds = "Route")]
    pub routes: LjosList,
}

#[ljos_impl]
impl Route {}

/// `Outlet` (Ljos): where a layout's page shows the route below it.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos", name = "Outlet", extends = Item)]
pub struct Outlet {
    #[ljos(base)]
    pub item: Item,
}

#[ljos_impl]
impl Outlet {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        let Some((router, depth)) = page_of(e, me) else {
            e.log(
                LogLevel::Warning,
                "ljos.router",
                "Outlet: not in a page a Router shows",
            );
            return Ok(());
        };
        let routers = Routers::of(e);
        let rendering = {
            let mut states = routers.states.borrow_mut();
            let state = states.entry(router).or_default();
            if state.outlets.len() <= depth {
                state.outlets.resize(depth + 1, None);
            }
            state.outlets[depth] = Some(me);
            state.rendering
        };
        if !rendering && let Err(why) = render(e, router) {
            // The location was shown already: the page below this outlet
            // is what is missing, and the log says why.
            e.log(LogLevel::Warning, "ljos.router", format!("Router: {why}"));
        }
        Ok(())
    }
}

/// `Link` (Ljos): an area that goes to a location when clicked.
#[derive(Debug, LjosObject)]
#[ljos(module = "Ljos", name = "Link", extends = MouseArea)]
pub struct Link {
    #[ljos(base)]
    pub area: MouseArea,
    /// A location, or a route's path filled from `params`.
    #[ljos(notify)]
    pub to: String,
    /// The parameters `to` is filled from.
    #[ljos(notify)]
    pub params: Value,
    /// The search, as an object.
    #[ljos(notify)]
    pub search: Value,
    /// Whether the location replaces the one the router is at.
    #[ljos(notify)]
    pub replace: bool,
    /// Whether the router is at the path the link goes to, with the
    /// search the link gives.
    #[ljos(notify, readonly)]
    pub active: bool,
}

/// `Qt.PointingHandCursor`.
const POINTING_HAND: i32 = 13;

impl Default for Link {
    fn default() -> Self {
        Self {
            area: MouseArea {
                cursor_shape: POINTING_HAND,
                ..MouseArea::default()
            },
            to: String::new(),
            params: Value::Undefined,
            search: Value::Undefined,
            replace: false,
            active: false,
        }
    }
}

#[ljos_impl]
impl Link {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        e.connect_by_name(me, "clicked", move |e, _| follow(e, me))?;
        e.bind_initial(me, Link::ACTIVE.index, move |e| {
            let Some(router) = router_of(e, me) else {
                return Value::Bool(false);
            };
            let Ok(to) = link_target(e, me) else {
                return Value::Bool(false);
            };
            let to = Location::parse(&to);
            let here = e.read(router, Router::PATH.index);
            if here.to_js_string().as_str() != to.path {
                return Value::Bool(false);
            }
            // The search the link gives has to be the router's too, read
            // as the route made it (`validateSearch`, which fills in what
            // the location left out) or else as the location wrote it.
            let made = entries(e, &e.read(router, Router::SEARCH.index));
            let written = e
                .get(router, Router::LOCATION)
                .map(|l: String| Location::parse(&l).search)
                .unwrap_or_default();
            Value::Bool(to.search.iter().all(|(name, value)| {
                match made.iter().find(|(k, _)| k == name) {
                    Some((_, v)) => text(e, v) == *value,
                    None => written.iter().any(|(k, v)| k == name && v == value),
                }
            }))
        })
    }
}

/// What the router's scripts need from the native side: the end of a
/// loader's promise. One per engine, made with the first loader that
/// gives a promise.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "RouterHelper", uncreatable)]
pub struct RouterHelper {}

#[ljos_impl]
impl RouterHelper {
    /// The loaders of navigation `number` gave `outcome`: their data, in
    /// order, when `ok`, else what one rejected with.
    #[ljos(invokable)]
    fn settle(cx: &Cx, number: i32, ok: bool, outcome: Value) {
        settle(cx.engine, number, ok, &outcome);
    }
}

// ---------------------------------------------------------------------
// The state the scripts do not see.

/// Every router of an engine, and what each needs.
#[derive(Default)]
struct Routers {
    /// Completed routers by when they were made; the dead are dropped
    /// as links are delivered.
    all: RefCell<Vec<(u64, ObjectId)>>,
    states: RefCell<FxHashMap<ObjectId, State>>,
    /// Links the application was opened at before it had a router, in
    /// the order they came.
    pending_urls: RefCell<Vec<String>>,
    /// The application's own code, which sees a link from outside before
    /// the routers do ([`set_link_handler`]).
    own_links: RefCell<Option<LinkHandler>>,
    /// The implicit sizes of outlets that follow their pages: the router
    /// bound them, so a new page may bind them again. One an author gave
    /// is not here and stays as given.
    sized: RefCell<Vec<(ObjectId, PropIndex)>>,
    driver: RefCell<Option<Value>>,
    /// The number of the last navigation, of any router: what a loader
    /// settles is found by it alone.
    next: Cell<i32>,
    /// Pages being made, with their router and depth: an `Outlet` that
    /// completes in one finds them here before the page is shown.
    making: RefCell<Vec<(ObjectId, ObjectId, usize)>>,
}

impl Routers {
    fn of(e: &Engine) -> Rc<Self> {
        e.extension::<Self>()
    }

    fn number(&self) -> i32 {
        let n = self.next.get().wrapping_add(1);
        self.next.set(n);
        n
    }
}

#[derive(Default)]
struct State {
    /// `None` until the first location is shown.
    history: Option<History>,
    /// What is shown now.
    current: Option<Prepared>,
    /// The navigation whose loaders are awaited.
    pending: Option<(i32, Prepared)>,
    /// The number of this router's last navigation: only a newer one of
    /// its own stops one it is running.
    latest: i32,
    /// The page shown at each depth.
    shown: Vec<Shown>,
    /// The outlet of each depth: the router itself at 0, the `Outlet` of
    /// the page at `d - 1` at `d`.
    outlets: Vec<Option<ObjectId>>,
    rendering: bool,
    /// A render was asked for while one ran.
    again: bool,
}

/// How a location goes into the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    Push,
    Replace,
    Back,
}

/// A location matched and made ready to show.
#[derive(Clone)]
struct Prepared {
    location: String,
    path: String,
    pattern: String,
    how: How,
    /// The routes shown, outermost first.
    chain: Vec<ObjectId>,
    /// The names of the parameters of each route's own pattern.
    names: Vec<Vec<String>>,
    params: Vec<(String, Value)>,
    search: Value,
    /// Each route's data; undefined where it has no loader.
    data: Vec<Value>,
}

struct Shown {
    route: ObjectId,
    outlet: ObjectId,
    page: ObjectId,
    /// What it was given.
    values: Vec<(String, Value)>,
}

// ---------------------------------------------------------------------
// Values from scripts.

/// `String(v)`.
fn text(e: &Engine, v: &Value) -> String {
    match v {
        Value::Undefined | Value::Null => String::new(),
        Value::Js(_) => e.js_text(v).unwrap_or_default(),
        other => other.to_js_string().to_string(),
    }
}

/// A member of an object from a script, or of a map.
fn member(e: &Engine, v: &Value, key: &str) -> Option<Value> {
    match v {
        Value::Map(fields) => fields
            .iter()
            .find(|(k, _)| k.as_str() == key)
            .map(|(_, v)| v.clone())
            .filter(|v| !matches!(v, Value::Undefined)),
        Value::Js(_) => e.js_member(v, key),
        _ => None,
    }
}

/// The entries of an object from a script, or of a map.
fn entries(e: &Engine, v: &Value) -> Vec<(String, Value)> {
    match v {
        Value::Map(fields) => fields
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
        Value::Js(_) => e.js_object_entries(v),
        _ => Vec::new(),
    }
}

/// The elements of an array from a script, or of a list.
fn elements(e: &Engine, v: &Value) -> Vec<Value> {
    match v {
        Value::List(items) => items.to_vec(),
        Value::Js(_) => {
            let n = member(e, v, "length")
                .and_then(|l| l.as_number())
                .unwrap_or(0.0);
            (0..n as usize)
                .map(|i| member(e, v, &i.to_string()).unwrap_or_default())
                .collect()
        }
        _ => Vec::new(),
    }
}

/// What a person reads of a value thrown or rejected with: an `Error`'s
/// message, or the value itself.
fn reason(e: &Engine, v: &Value) -> String {
    member(e, v, "message")
        .map(|m| text(e, &m))
        .unwrap_or_else(|| text(e, v))
}

fn thrown(e: &Engine, err: &JsError) -> String {
    match err {
        JsError::Thrown { value, message, .. } => {
            let r = reason(e, value);
            if r.is_empty() { message.clone() } else { r }
        }
        other => other.to_string(),
    }
}

fn callable(e: &Engine, v: &Value) -> bool {
    e.is_callable(v)
}

fn thenable(e: &Engine, v: &Value) -> bool {
    member(e, v, "then").is_some_and(|t| callable(e, &t))
}

fn strings(pairs: &[(String, String)]) -> Value {
    Value::map(
        pairs
            .iter()
            .map(|(k, v)| (k.clone(), Value::from(v.as_str()))),
    )
}

// ---------------------------------------------------------------------
// Navigating.

/// The location `to` names with `options`: a path with `:name` or `*`, or
/// any `params` given, is filled; a `search` given is written after it.
fn resolve(e: &Engine, to: &str, options: &Value) -> Result<String, String> {
    let (rest, hash) = match to.split_once('#') {
        Some((r, h)) => (r, Some(h)),
        None => (to, None),
    };
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let params = member(e, options, "params");
    let filled = if params.is_some() || path.contains(':') || path.contains('*') {
        let pattern = Pattern::parse(path).map_err(|err| err.to_string())?;
        let given: Vec<(String, String)> = params
            .map(|p| entries(e, &p))
            .unwrap_or_default()
            .into_iter()
            .map(|(k, v)| (k, text(e, &v)))
            .collect();
        pattern
            .fill(given.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .map_err(|err| err.to_string())?
    } else {
        path.to_owned()
    };
    let mut location = Location::parse(&format!("{filled}?{query}"));
    if let Some(search) = member(e, options, "search") {
        for (k, v) in entries(e, &search) {
            if v.is_nullish() {
                location.search.retain(|(n, _)| *n != k);
                continue;
            }
            // The search is read as a record, the last pair of a name
            // winning: so the first pair takes the value and the later
            // ones of that name go, or the one given would be read past.
            let v = text(e, &v);
            let mut kept = false;
            location.search.retain_mut(|(n, slot)| {
                if *n != k {
                    return true;
                }
                if kept {
                    return false;
                }
                kept = true;
                slot.clone_from(&v);
                true
            });
            if !kept {
                location.search.push((k, v));
            }
        }
    }
    location.hash = hash.map(str::to_owned);
    Ok(location.to_string())
}

/// The route tree as it is now, with the `Route` of each id.
fn table(e: &Engine, router: ObjectId) -> (Table, Vec<ObjectId>) {
    fn add(
        e: &Engine,
        t: &mut Table,
        objs: &mut Vec<ObjectId>,
        parent: Option<RouteId>,
        route: ObjectId,
    ) {
        if !e.inherits(route, Route::static_meta()) {
            return;
        }
        let path = e.get(route, Route::PATH).unwrap_or_default();
        let id = match t.add(parent, &path) {
            Ok(id) => id,
            Err(err) => {
                e.log(LogLevel::Warning, "ljos.router", format!("Route: {err}"));
                return;
            }
        };
        objs.push(route);
        for i in 0..e.list_count(route, Route::ROUTES.index) {
            if let Some(child) = e.list_at(route, Route::ROUTES.index, i) {
                add(e, t, objs, Some(id), child);
            }
        }
    }
    let mut t = Table::new();
    let mut objs = Vec::new();
    e.untrack(|| {
        for i in 0..e.list_count(router, Router::ROUTES.index) {
            if let Some(r) = e.list_at(router, Router::ROUTES.index, i) {
                add(e, &mut t, &mut objs, None, r);
            }
        }
    });
    (t, objs)
}

/// Goes to `location`, as [`go_from`] says, for no redirect yet.
fn go(e: &Engine, me: ObjectId, location: &str, how: How) {
    go_from(e, me, location, how, 0, location);
}

/// Matches `location`, runs its routes' scripts and shows it, or waits
/// for its loaders, or refuses it. `redirects` were gone through from
/// `first`.
fn go_from(e: &Engine, me: ObjectId, location: &str, how: How, redirects: u8, first: &str) {
    if !e.is_alive(me) {
        return;
    }
    let routers = Routers::of(e);
    // Whatever an older navigation waits for is this one's to drop.
    let number = routers.number();
    if let Some(s) = routers.states.borrow_mut().get_mut(&me) {
        s.pending = None;
        s.latest = number;
    }
    let loc = Location::parse(location);
    let location = loc.to_string();
    let (table, objs) = table(e, me);
    let Some(m) = table.find(&loc) else {
        return refuse(e, me, &format!("no route matches {}", loc.path));
    };
    let chain: Vec<ObjectId> = m.chain.iter().map(|id| objs[*id]).collect();
    let names: Vec<Vec<String>> = m
        .chain
        .iter()
        .map(|id| table.pattern(*id).params().map(str::to_owned).collect())
        .collect();
    let leaf = *m.chain.last().unwrap_or(&0);
    let pattern = table.pattern(leaf).to_string();

    let route_fn = |r: ObjectId, p| e.untrack(|| e.read(r, p));
    // A route's script may navigate this router: the navigation it starts
    // is newer and wins, and this one stops where it is, storing and
    // refusing nothing. One of another router stops nothing here.
    let newer = || {
        routers
            .states
            .borrow()
            .get(&me)
            .is_some_and(|s| s.latest != number)
    };
    // The parameters, as each route's script makes them.
    let mut params: Vec<(String, Value)> = m
        .params
        .iter()
        .map(|(k, v)| (k.clone(), Value::from(v.as_str())))
        .collect();
    for r in &chain {
        let f = route_fn(*r, Route::PARSE_PARAMS.index);
        if !callable(e, &f) {
            continue;
        }
        let raw = strings(&m.params);
        let called = e.try_call_js(&f, &[raw]);
        if newer() {
            return;
        }
        match called {
            Ok(made) => {
                for (k, v) in entries(e, &made) {
                    match params.iter_mut().find(|(n, _)| *n == k) {
                        Some(slot) => slot.1 = v,
                        None => params.push((k, v)),
                    }
                }
            }
            Err(err) => return refuse(e, me, &thrown(e, &err)),
        }
    }
    // The search, as the routes' scripts make it.
    let raw_search = strings(&loc.search);
    let mut made: Vec<Value> = Vec::new();
    for r in &chain {
        let f = route_fn(*r, Route::VALIDATE_SEARCH.index);
        if !callable(e, &f) {
            continue;
        }
        let called = e.try_call_js(&f, std::slice::from_ref(&raw_search));
        if newer() {
            return;
        }
        match called {
            Ok(v) => made.push(v),
            Err(err) => return refuse(e, me, &thrown(e, &err)),
        }
    }
    let search = match made.len() {
        0 => raw_search,
        1 => made.pop().unwrap_or_default(),
        _ => {
            let mut all: Vec<(String, Value)> = Vec::new();
            for v in &made {
                for (k, v) in entries(e, v) {
                    all.retain(|(n, _)| *n != k);
                    all.push((k, v));
                }
            }
            Value::map(all)
        }
    };
    let ctx = Value::map([
        ("params", Value::map(params.clone())),
        ("search", search.clone()),
        ("location", Value::from(location.as_str())),
    ]);
    // Guards, outermost first.
    for r in &chain {
        let f = route_fn(*r, Route::BEFORE_LOAD.index);
        if !callable(e, &f) {
            continue;
        }
        let called = e.try_call_js(&f, std::slice::from_ref(&ctx));
        if newer() {
            return;
        }
        match called {
            Ok(Value::String(to)) if !to.is_empty() => {
                if redirects >= MAX_REDIRECTS {
                    return refuse(e, me, &format!("too many redirects from {first}"));
                }
                return go_from(e, me, &to, how, redirects + 1, first);
            }
            Ok(_) => {}
            Err(err) => return refuse(e, me, &thrown(e, &err)),
        }
    }
    // Loaders: their data now, or promises of it.
    let mut data = Vec::with_capacity(chain.len());
    let mut waits = false;
    for r in &chain {
        let f = route_fn(*r, Route::LOAD.index);
        if !callable(e, &f) {
            data.push(Value::Undefined);
            continue;
        }
        let called = e.try_call_js(&f, std::slice::from_ref(&ctx));
        if newer() {
            return;
        }
        match called {
            Ok(v) => {
                waits |= thenable(e, &v);
                data.push(v);
            }
            Err(err) => return refuse(e, me, &thrown(e, &err)),
        }
    }
    let prepared = Prepared {
        location,
        path: loc.path.clone(),
        pattern,
        how,
        chain,
        names,
        params,
        search,
        data,
    };
    if !waits {
        return commit(e, me, prepared);
    }
    let Some(driver) = driver(e) else {
        return refuse(e, me, "the loaders could not be waited for");
    };
    let all = Value::list(prepared.data.clone());
    if let Some(s) = routers.states.borrow_mut().get_mut(&me) {
        s.pending = Some((number, prepared));
    }
    // What waits says nothing of a navigation refused before it.
    e.batch(|| {
        set(e, me, Router::LOADING.index, Value::Bool(true));
        set(e, me, Router::ERROR.index, Value::from(""));
    });
    if let Err(err) = e.try_call_js(&driver, &[Value::Int(number), all]) {
        refuse(e, me, &thrown(e, &err));
    }
}

/// The loaders of navigation `number` settled.
fn settle(e: &Engine, number: i32, ok: bool, outcome: &Value) {
    let routers = Routers::of(e);
    let found = {
        let mut states = routers.states.borrow_mut();
        states.iter_mut().find_map(|(r, s)| {
            if s.pending.as_ref().is_some_and(|(n, _)| *n == number) {
                s.pending.take().map(|(_, p)| (*r, p))
            } else {
                None
            }
        })
    };
    let Some((me, mut prepared)) = found else {
        return;
    };
    if !e.is_alive(me) {
        return;
    }
    if !ok {
        return refuse(e, me, &reason(e, outcome));
    }
    let data = elements(e, outcome);
    if data.len() == prepared.data.len() {
        prepared.data = data;
    }
    commit(e, me, prepared);
}

/// Refuses a navigation: the router stays where it was and says why.
fn refuse(e: &Engine, me: ObjectId, why: &str) {
    let routers = Routers::of(e);
    if let Some(s) = routers.states.borrow_mut().get_mut(&me) {
        s.pending = None;
    }
    fail(e, me, why);
}

/// Says why a navigation failed, leaving what waits alone: a navigation
/// started while it was being shown is newer, and still settles.
fn fail(e: &Engine, me: ObjectId, why: &str) {
    e.log(LogLevel::Warning, "ljos.router", format!("Router: {why}"));
    let loading = waiting(e, me);
    e.batch(|| {
        set(e, me, Router::LOADING.index, Value::Bool(loading));
        set(e, me, Router::ERROR.index, Value::from(why));
    });
}

/// Whether the router waits for a navigation's loaders.
fn waiting(e: &Engine, me: ObjectId) -> bool {
    Routers::of(e)
        .states
        .borrow()
        .get(&me)
        .is_some_and(|s| s.pending.is_some())
}

/// Why a router that was told it is going goes nowhere.
const LET_GO: &str = "it was let go with the tree it is in";

/// Shows a location that is ready, or refuses it when its pages cannot be
/// made.
fn commit(e: &Engine, me: ObjectId, p: Prepared) {
    // Told that it is going, it makes no page to show there, and so does
    // not say that it went.
    if e.past_making(me) {
        return refuse(e, me, LET_GO);
    }
    let routers = Routers::of(e);
    // Known before anything is taken down: what is shown stays as it is.
    if let Some(at) = p.chain.iter().position(|r| component(e, *r).is_none()) {
        return refuse(e, me, &no_component(&p, at));
    }
    let (before, can_go_back) = {
        let mut states = routers.states.borrow_mut();
        let Some(s) = states.get_mut(&me) else {
            return;
        };
        let before = (s.history.clone(), s.current.clone());
        match (&mut s.history, p.how) {
            (None, _) => s.history = Some(History::new(p.location.clone())),
            (Some(h), How::Back) => {
                h.back();
                h.replace(p.location.clone());
            }
            (Some(h), How::Replace) => h.replace(p.location.clone()),
            (Some(h), How::Push) if h.current() == p.location => {}
            (Some(h), How::Push) => h.push(p.location.clone()),
        }
        s.current = Some(p.clone());
        (before, s.history.as_ref().is_some_and(History::can_go_back))
    };
    publish(e, me, Some(&p), can_go_back);
    // What hears of the location may have let the router go: it shows no
    // page of it then, and so is not there either.
    let shown = if e.past_making(me) {
        Err(LET_GO.to_string())
    } else {
        render(e, me)
    };
    if let Err(why) = shown {
        // Back where it was, unless what was made went somewhere else
        // meanwhile: that navigation is the router's now.
        let restored = {
            let mut states = routers.states.borrow_mut();
            states
                .get_mut(&me)
                .filter(|s| s.current.as_ref().is_some_and(|c| c.location == p.location))
                .map(|s| {
                    let (history, current) = before;
                    s.history = history;
                    s.current = current.clone();
                    (
                        current,
                        s.history.as_ref().is_some_and(History::can_go_back),
                    )
                })
        };
        if let Some((current, can_go_back)) = restored {
            publish(e, me, current.as_ref(), can_go_back);
            if current.is_none() {
                drop_from(e, me, 0);
            } else {
                let _ = render(e, me);
            }
        }
        return fail(e, me, &why);
    }
    let _ = e.emit_by_name(me, "navigated", &[]);
    e.request_wake();
}

/// Writes where the router is, `None` being where it is before its first
/// location.
fn publish(e: &Engine, me: ObjectId, p: Option<&Prepared>, can_go_back: bool) {
    let none = || Value::map(Vec::<(&str, Value)>::new());
    let (location, path, pattern) = p.map_or(("", "", ""), |p| {
        (p.location.as_str(), p.path.as_str(), p.pattern.as_str())
    });
    let loading = waiting(e, me);
    e.batch(|| {
        set(e, me, Router::LOCATION.index, Value::from(location));
        set(e, me, Router::PATH.index, Value::from(path));
        set(e, me, Router::PATTERN.index, Value::from(pattern));
        set(
            e,
            me,
            Router::PARAMS.index,
            p.map_or_else(none, |p| Value::map(p.params.clone())),
        );
        set(
            e,
            me,
            Router::SEARCH.index,
            p.map_or_else(none, |p| p.search.clone()),
        );
        set(e, me, Router::LOADING.index, Value::Bool(loading));
        set(e, me, Router::ERROR.index, Value::from(""));
        set(e, me, Router::CAN_GO_BACK.index, Value::Bool(can_go_back));
    });
}

/// The component a route shows.
fn component(e: &Engine, route: ObjectId) -> Option<ObjectId> {
    e.untrack(|| e.read(route, Route::COMPONENT.index))
        .as_object()
}

/// Why the route at `depth` of `p` shows nothing.
fn no_component(p: &Prepared, depth: usize) -> String {
    if depth + 1 == p.chain.len() {
        format!("the route {} has no component", p.pattern)
    } else {
        format!("a route above {} has no component", p.pattern)
    }
}

/// Goes to the location before; false when there is none.
fn go_back(e: &Engine, me: ObjectId) -> bool {
    let previous = Routers::of(e)
        .states
        .borrow()
        .get(&me)
        .and_then(|s| s.history.as_ref()?.previous().map(str::to_owned));
    let Some(previous) = previous else {
        return false;
    };
    go(e, me, &previous, How::Back);
    true
}

fn set(e: &Engine, o: ObjectId, p: ljos_engine::PropIndex, v: Value) {
    let _ = e.write_internal(o, p, v, WriteKind::Imperative);
}

/// The JS end of the loaders: waits for all of them and settles through
/// the helper.
const DRIVER: &str = r#"(function (helper) {
  "use strict";
  return (number, values) => {
    Promise.all(Array.from(values)).then(
      (data) => helper.settle(number, true, data),
      (error) => helper.settle(number, false, error),
    );
  };
})"#;

fn driver(e: &Engine) -> Option<Value> {
    let routers = Routers::of(e);
    if let Some(d) = routers.driver.borrow().as_ref() {
        return Some(d.clone());
    }
    let helper = e.create_native_incomplete(RouterHelper {}, None).ok()?;
    let made = e.eval_js(DRIVER).and_then(|install| {
        e.try_call_js(&install, &[Value::Object(helper)])
            .map_err(|err| EngineError::Invoke(err.to_string()))
    });
    let Ok(wait) = made else {
        e.destroy_now(helper);
        return None;
    };
    *routers.driver.borrow_mut() = Some(wait.clone());
    Some(wait)
}

// ---------------------------------------------------------------------
// Showing pages.

fn required_names(e: &Engine, obj: ObjectId) -> Vec<String> {
    e.meta_of(obj)
        .map(|m| {
            m.properties
                .iter()
                .filter(|p| p.flags.contains(PropertyFlags::REQUIRED))
                .map(|p| p.name.to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// What the page at `depth` is given: its own route's parameters, the
/// search, its data and the location.
fn values(p: &Prepared, depth: usize) -> Vec<(String, Value)> {
    let mut out: Vec<(String, Value)> = p.names[depth]
        .iter()
        .map(|n| {
            let v = p
                .params
                .iter()
                .find(|(k, _)| k == n)
                .map(|(_, v)| v.clone())
                .unwrap_or_default();
            (n.clone(), v)
        })
        .collect();
    out.push(("search".into(), p.search.clone()));
    out.push(("loaderData".into(), p.data[depth].clone()));
    out.push(("location".into(), Value::from(p.location.as_str())));
    out
}

fn same(a: &Value, b: &Value) -> bool {
    a.strict_equals(b) || a.change_equals(b)
}

/// Shows the current location's pages, keeping those shown for the same
/// route. Runs again when what it made asks for a render. Says why when a
/// page could not be made.
fn render(e: &Engine, me: ObjectId) -> Result<(), String> {
    // Told that it is going, it keeps the pages it shows.
    if e.past_making(me) {
        return Ok(());
    }
    let routers = Routers::of(e);
    {
        let mut states = routers.states.borrow_mut();
        let Some(s) = states.get_mut(&me) else {
            return Ok(());
        };
        if s.rendering {
            s.again = true;
            return Ok(());
        }
        s.rendering = true;
    }
    let mut shown = Ok(());
    for _ in 0..16 {
        let once = e.untrack(|| render_once(e, me));
        if shown.is_ok() {
            shown = once;
        }
        let mut states = routers.states.borrow_mut();
        let Some(s) = states.get_mut(&me) else {
            return shown;
        };
        if !std::mem::take(&mut s.again) {
            break;
        }
    }
    if let Some(s) = routers.states.borrow_mut().get_mut(&me) {
        s.rendering = false;
    }
    shown
}

fn render_once(e: &Engine, me: ObjectId) -> Result<(), String> {
    let routers = Routers::of(e);
    let Some(p) = routers
        .states
        .borrow()
        .get(&me)
        .and_then(|s| s.current.clone())
    else {
        return Ok(());
    };
    let mut staged = None;
    let shown = render_chain(e, me, &p, &mut staged);
    match (shown, staged) {
        (Ok(()), Some(old)) => {
            destroy_pages(e, old.shown.into_iter().map(|x| x.page).collect());
            Ok(())
        }
        (Err(why), Some(old)) => {
            unstage(e, me, old);
            Err(why)
        }
        (shown, None) => shown,
    }
}

/// The pages a render takes down, kept until the pages that replace them
/// are made: a page that cannot be made leaves these as they were, with
/// what was typed into them.
struct Staged {
    depth: usize,
    shown: Vec<Shown>,
    outlets: Vec<Option<ObjectId>>,
}

/// Takes the pages at `depth` and below out of what is shown, keeping
/// them; the first time only, as deeper pages are this render's own.
fn stage(e: &Engine, me: ObjectId, depth: usize, staged: &mut Option<Staged>) {
    if staged.is_some() {
        drop_from(e, me, depth);
        return;
    }
    let routers = Routers::of(e);
    let mut states = routers.states.borrow_mut();
    let Some(s) = states.get_mut(&me) else {
        return;
    };
    let shown = s.shown.split_off(depth.min(s.shown.len()));
    let outlets = s.outlets.split_off((depth + 1).min(s.outlets.len()));
    *staged = Some(Staged {
        depth,
        shown,
        outlets,
    });
}

/// Takes away what a render that failed made and shows the pages it
/// took down again.
fn unstage(e: &Engine, me: ObjectId, old: Staged) {
    drop_from(e, me, old.depth);
    let routers = Routers::of(e);
    let first = old.shown.first().map(|x| (x.page, x.outlet));
    if let Some(s) = routers.states.borrow_mut().get_mut(&me) {
        s.shown.truncate(old.depth);
        s.shown.extend(old.shown);
        s.outlets.truncate(old.depth + 1);
        s.outlets.extend(old.outlets);
    }
    // The outlet followed the page that was made: it follows this one again.
    if let Some((page, outlet)) = first
        && e.is_alive(page)
    {
        fill(e, page, outlet, old.depth == 0);
    }
}

fn render_chain(
    e: &Engine,
    me: ObjectId,
    p: &Prepared,
    staged: &mut Option<Staged>,
) -> Result<(), String> {
    let routers = Routers::of(e);
    for depth in 0..p.chain.len() {
        let route = p.chain[depth];
        let outlet = if depth == 0 {
            Some(me)
        } else {
            routers
                .states
                .borrow()
                .get(&me)
                .and_then(|s| s.outlets.get(depth).copied().flatten())
                .filter(|o| e.is_alive(*o))
        };
        let Some(outlet) = outlet else {
            // The page above has no outlet (yet): nothing deeper shows.
            drop_from(e, me, depth);
            return Ok(());
        };
        let given = values(p, depth);
        let kept = {
            let states = routers.states.borrow();
            states.get(&me).and_then(|s| {
                let shown = s.shown.get(depth)?;
                (shown.route == route && shown.outlet == outlet && e.is_alive(shown.page))
                    .then(|| (shown.page, shown.values.clone()))
            })
        };
        if let Some((page, old)) = kept {
            let required = required_names(e, page);
            let keep = if required.is_empty() {
                // It is made again only for parameters of its own that
                // changed; the search, its data and the location it finds
                // in its context are written there.
                let own = p.names[depth].iter().all(|n| {
                    let a = old.iter().find(|(k, _)| k == n).map(|(_, v)| v);
                    let b = given.iter().find(|(k, _)| k == n).map(|(_, v)| v);
                    matches!((a, b), (Some(a), Some(b)) if same(a, b))
                });
                own && rewrite_context(e, page, &old, &given)
            } else {
                e.batch(|| rewrite_required(e, page, &required, &old, &given))
                    .map_err(|why| format!("the page of {} could not be given {why}", p.pattern))?;
                true
            };
            if keep {
                if let Some(shown) = routers
                    .states
                    .borrow_mut()
                    .get_mut(&me)
                    .and_then(|s| s.shown.get_mut(depth))
                {
                    shown.values = given;
                }
                continue;
            }
        }
        stage(e, me, depth, staged);
        let Some(component) = component(e, route) else {
            return Err(no_component(p, depth));
        };
        let refs: Vec<(&str, Value)> = given.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
        let made = e.create_in_context(component, Some(outlet), &refs, |e, root| {
            Routers::of(e).making.borrow_mut().push((root, me, depth));
            if is_item(e, root) {
                let _ = tree::set_parent_item(e, root, Some(outlet));
            }
        });
        let page = match made {
            Ok(page) => page,
            Err(err) => {
                routers
                    .making
                    .borrow_mut()
                    .retain(|(_, r, d)| !(*r == me && *d == depth));
                return Err(format!(
                    "the page of {} could not be made: {err}",
                    p.pattern
                ));
            }
        };
        routers.making.borrow_mut().retain(|(o, _, _)| *o != page);
        fill(e, page, outlet, depth == 0);
        if let Some(s) = routers.states.borrow_mut().get_mut(&me) {
            s.shown.truncate(depth);
            s.shown.push(Shown {
                route,
                outlet,
                page,
                values: given,
            });
        }
    }
    drop_from(e, me, p.chain.len());
    Ok(())
}

/// Writes the required properties of a kept page that changed. One that
/// turns its new value down puts back those written before it, so the
/// page reads all it had, and says which (`name: why`).
fn rewrite_required(
    e: &Engine,
    page: ObjectId,
    required: &[String],
    old: &[(String, Value)],
    given: &[(String, Value)],
) -> Result<(), String> {
    let mut written: Vec<(PropIndex, Value)> = Vec::new();
    for (name, v) in given {
        if !required.contains(name) {
            continue;
        }
        let changed = old
            .iter()
            .find(|(k, _)| k == name)
            .is_none_or(|(_, o)| !same(o, v));
        let Some(idx) = e.find_property(page, name).filter(|_| changed) else {
            continue;
        };
        let before = e.read(page, idx);
        if let Err(err) = e.write_internal(page, idx, v.clone(), WriteKind::Imperative) {
            for (idx, v) in written.into_iter().rev() {
                let _ = e.write_internal(page, idx, v, WriteKind::Imperative);
            }
            return Err(format!("{name}: {err}"));
        }
        written.push((idx, before));
    }
    Ok(())
}

/// Writes what changed of `given` into the object the context of `page`
/// finds it in, so that what reads it there sees the new value; false when
/// something changed and there is no such object to write it to.
fn rewrite_context(
    e: &Engine,
    page: ObjectId,
    old: &[(String, Value)],
    given: &[(String, Value)],
) -> bool {
    let changed: Vec<&(String, Value)> = given
        .iter()
        .filter(|(name, v)| {
            old.iter()
                .find(|(k, _)| k == name)
                .is_none_or(|(_, o)| !same(o, v))
        })
        .collect();
    if changed.is_empty() {
        return true;
    }
    let Some(row) = e.context_of(page).and_then(|ctx| e.context_object(ctx)) else {
        return false;
    };
    let props: Option<Vec<_>> = changed
        .iter()
        .map(|(name, v)| Some((e.find_property(row, name)?, v.clone())))
        .collect();
    let Some(props) = props else {
        return false;
    };
    e.batch(|| {
        for (idx, v) in props {
            let _ = e.write_internal(row, idx, v, WriteKind::Imperative);
        }
    });
    true
}

/// A page with no size of its own fills its outlet; an outlet with no
/// size of its own is as big as its page wants.
fn fill(e: &Engine, page: ObjectId, outlet: ObjectId, in_router: bool) {
    if !is_item(e, page) {
        return;
    }
    for (size, implicit) in [
        (Item::WIDTH.index, Item::IMPLICIT_WIDTH.index),
        (Item::HEIGHT.index, Item::IMPLICIT_HEIGHT.index),
    ] {
        let _ = e.bind_default(page, size, move |e| {
            let o = e.read(outlet, size);
            if o.as_number().is_some_and(|n| n > 0.0) {
                o
            } else {
                e.read(page, implicit)
            }
        });
        if !in_router && follows(e, outlet, implicit) {
            let _ = e.bind(outlet, implicit, move |e| e.read(page, implicit));
        }
    }
}

/// Whether an outlet's implicit size is the router's to bind to its page:
/// one an author gave stays as given.
fn follows(e: &Engine, outlet: ObjectId, implicit: PropIndex) -> bool {
    let routers = Routers::of(e);
    let mut sized = routers.sized.borrow_mut();
    sized.retain(|(o, _)| e.is_alive(*o));
    if sized.contains(&(outlet, implicit)) {
        return true;
    }
    let free = matches!(
        e.provenance(outlet, implicit),
        Some(Provenance::Default | Provenance::Animated | Provenance::Host) | None
    );
    if free {
        sized.push((outlet, implicit));
    }
    free
}

/// Takes away the pages at `depth` and below.
fn drop_from(e: &Engine, me: ObjectId, depth: usize) {
    let routers = Routers::of(e);
    let gone: Vec<ObjectId> = {
        let mut states = routers.states.borrow_mut();
        let Some(s) = states.get_mut(&me) else {
            return;
        };
        if s.outlets.len() > depth + 1 {
            s.outlets.truncate(depth + 1);
        }
        s.shown
            .drain(depth.min(s.shown.len())..)
            .map(|x| x.page)
            .collect()
    };
    destroy_pages(e, gone);
}

/// Destroys pages, the deepest first.
fn destroy_pages(e: &Engine, gone: Vec<ObjectId>) {
    for page in gone.into_iter().rev() {
        if e.is_alive(page) {
            if is_item(e, page) {
                let _ = tree::set_parent_item(e, page, None);
            }
            e.destroy(page);
        }
    }
}

/// The router and depth of the page `obj` is in, being made or shown.
fn page_of(e: &Engine, obj: ObjectId) -> Option<(ObjectId, usize)> {
    let routers = Routers::of(e);
    let mut cur = e.visual_parent(obj).or_else(|| e.owner(obj));
    for _ in 0..4096 {
        let o = cur?;
        if let Some((_, r, d)) = routers.making.borrow().iter().find(|(p, _, _)| *p == o) {
            return Some((*r, d + 1));
        }
        let shown = routers.states.borrow().iter().find_map(|(r, s)| {
            s.shown
                .iter()
                .position(|x| x.page == o)
                .map(|d| (*r, d + 1))
        });
        if shown.is_some() {
            return shown;
        }
        cur = e.visual_parent(o).or_else(|| e.owner(o));
    }
    None
}

/// The router `obj` is in, or the first one when it is in none.
fn router_of(e: &Engine, obj: ObjectId) -> Option<ObjectId> {
    let mut cur = e.visual_parent(obj).or_else(|| e.owner(obj));
    for _ in 0..4096 {
        let Some(o) = cur else {
            break;
        };
        if e.inherits(o, Router::static_meta()) {
            return Some(o);
        }
        cur = e.visual_parent(o).or_else(|| e.owner(o));
    }
    routers(e).into_iter().next()
}

/// The append hook of `Router.routes`: a `Route` is a route, anything
/// else the router's own, as in any item.
fn router_append(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    if cx.engine.inherits(child, Route::static_meta()) {
        cx.engine.list_push(cx.this, Router::ROUTES.index, child)
    } else {
        tree::item_data_append(cx, child)
    }
}

// ---------------------------------------------------------------------
// Back, links and links from outside.

/// The router's own `Back`: enabled while there is a location to go
/// back to; its swipe is the router's `backProgress`.
fn make_back(e: &Engine, me: ObjectId) -> Result<(), EngineError> {
    let back = e.create_native_incomplete(Back::default(), Some(me))?;
    e.bind(back, Back::ENABLED.index, move |e| {
        e.read(me, Router::CAN_GO_BACK.index)
    })?;
    e.complete(back)?;
    e.connect_by_name(back, "invoked", move |e, _| {
        go_back(e, me);
    })?;
    e.watch(back, Back::PROGRESS.index, move |e, v| {
        set(e, me, Router::BACK_PROGRESS.index, v.clone());
    })?;
    Ok(())
}

/// Where a `Link` goes.
fn link_target(e: &Engine, link: ObjectId) -> Result<String, String> {
    let to = e.get(link, Link::TO).unwrap_or_default();
    if to.is_empty() {
        return Err("Link: no `to`".into());
    }
    let params = e.read(link, Link::PARAMS.index);
    let search = e.read(link, Link::SEARCH.index);
    let mut options = Vec::new();
    if !params.is_nullish() {
        options.push(("params", params));
    }
    if !search.is_nullish() {
        options.push(("search", search));
    }
    resolve(e, &to, &Value::map(options))
}

/// A `Link` was clicked.
fn follow(e: &Engine, link: ObjectId) {
    // A link with no `to` goes nowhere, not to `/`.
    if e.untrack(|| e.get(link, Link::TO))
        .unwrap_or_default()
        .is_empty()
    {
        e.log(LogLevel::Warning, "ljos.router", "Link: no `to`");
        return;
    }
    let Some(router) = router_of(e, link) else {
        e.log(
            LogLevel::Warning,
            "ljos.router",
            "Link: no Router to go through",
        );
        return;
    };
    let replace = e.get(link, Link::REPLACE).unwrap_or(false);
    match e.untrack(|| link_target(e, link)) {
        Ok(to) => go(
            e,
            router,
            &to,
            if replace { How::Replace } else { How::Push },
        ),
        Err(why) => refuse(e, router, &why),
    }
}

/// The location a link from outside opens in `router`, if it is its.
fn link_location(e: &Engine, router: ObjectId, url: &str) -> Option<String> {
    let scheme = e
        .untrack(|| e.get(router, Router::SCHEME))
        .unwrap_or_default();
    let hosts = e
        .untrack(|| e.get(router, Router::HOSTS))
        .unwrap_or_default();
    let hosts: Vec<&str> = hosts.iter().map(String::as_str).collect();
    ljos_route::deep_link(url, Some(&scheme), &hosts)
}

/// The routers of an engine that are alive, in the order they were made.
pub fn routers(engine: &Engine) -> Vec<ObjectId> {
    let r = Routers::of(engine);
    r.all.borrow_mut().retain(|(_, o)| engine.is_alive(*o));
    r.all.borrow().iter().map(|(_, o)| *o).collect()
}

/// What became of a link [`deliver_url`] was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    /// The application's own code took it ([`set_link_handler`]), or a
    /// router took it and went there.
    Taken,
    /// The application has no router yet: the link waits for the first
    /// one, which takes it or says, in the log, that no router does.
    Waiting,
    /// No router takes it: it is the system's to open elsewhere.
    NotTaken,
}

/// What [`set_link_handler`] keeps: true takes the link.
type LinkHandler = Rc<dyn Fn(&Engine, &str) -> bool>;

/// Gives every link the system opens the application at to `handler`
/// before any router, for an application that handles links in its own
/// code rather than (or as well as) in QML. `handler` answers true for a
/// link it takes, which then goes no further; one it answers false for
/// goes on to the routers as if there were no handler, and waits for a
/// router when there is none yet. A second call replaces the first.
///
/// Every host hands its links to [`deliver_url`], so the handler sees the
/// links of each platform alike, those the application was started at
/// first. It runs on the engine's thread and may navigate, deliver
/// another link or set another handler.
pub fn set_link_handler(engine: &Engine, handler: impl Fn(&Engine, &str) -> bool + 'static) {
    *Routers::of(engine).own_links.borrow_mut() = Some(Rc::new(handler));
}

/// Hands a link the system opened the application at to the application's
/// own code, when it set a handler ([`set_link_handler`]), and else to the
/// first router that takes it: its `scheme`, or https on one of its
/// `hosts`. Before the application has a router, a link its own code did
/// not take waits, behind any that came before it, for the first one,
/// which starts at the first it takes.
pub fn deliver_url(engine: &Engine, url: &str) -> Delivery {
    // A clone, not a borrow: the handler may set another while it runs.
    let own = Routers::of(engine).own_links.borrow().clone();
    if own.is_some_and(|take| take(engine, url)) {
        return Delivery::Taken;
    }
    let all = routers(engine);
    if all.is_empty() {
        engine.log(
            LogLevel::Info,
            "ljos.router",
            format!("Router: {url} waits for a router: the application has none yet"),
        );
        Routers::of(engine)
            .pending_urls
            .borrow_mut()
            .push(url.to_owned());
        return Delivery::Waiting;
    }
    for r in all {
        if let Some(location) = link_location(engine, r, url) {
            go(engine, r, &location, How::Push);
            return Delivery::Taken;
        }
    }
    Delivery::NotTaken
}

/// Why [`navigate_to`] sent no router: a caller that retries tells a
/// target nothing takes from one a router took and turned down.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NavigateError {
    /// No router takes the location or link: there is none, or none has
    /// its scheme or host.
    #[error("{0}")]
    NoRouter(String),
    /// A router took it and refused it: no route matches, a guard or
    /// loader turned it down, or its redirects never ended. Its `error`.
    #[error("{0}")]
    Refused(String),
}

/// Sends a router to a location, as `navigate` does: `to` is a location
/// (`/users/3`) for the first router, or a link from outside for the
/// router that takes it. The router and the location it is at then, or
/// why none went.
///
/// # Errors
/// No router takes `to`, or the router refused it.
pub fn navigate_to(engine: &Engine, to: &str) -> Result<(ObjectId, String), NavigateError> {
    let all = routers(engine);
    let (router, location) = if to.starts_with('/') {
        let r = all
            .first()
            .copied()
            .ok_or_else(|| NavigateError::NoRouter("the application has no router".into()))?;
        (r, to.to_owned())
    } else {
        all.iter()
            .find_map(|r| link_location(engine, *r, to).map(|l| (*r, l)))
            .ok_or_else(|| NavigateError::NoRouter(format!("no router takes {to}")))?
    };
    go(engine, router, &location, How::Push);
    let error = engine.get(router, Router::ERROR).unwrap_or_default();
    if !error.is_empty() {
        return Err(NavigateError::Refused(error));
    }
    let at = engine.get(router, Router::LOCATION).unwrap_or_default();
    Ok((router, at))
}

/// What a tool or the Observer shows of a router.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RouterInfo {
    pub object_name: String,
    pub location: String,
    pub pattern: String,
    pub params: Vec<(String, String)>,
    pub search: Vec<(String, String)>,
    pub loading: bool,
    pub error: String,
    /// The locations Back goes through, the first first.
    pub history: Vec<String>,
    /// Where in `history` the router is.
    pub index: usize,
    /// Every route's path from the root, in the order they are declared.
    pub routes: Vec<String>,
}

/// What `router` shows now; `None` for an object that is not one.
pub fn router_info(engine: &Engine, router: ObjectId) -> Option<RouterInfo> {
    if !engine.is_alive(router) || !engine.inherits(router, Router::static_meta()) {
        return None;
    }
    let e = engine;
    let pairs = |v: &Value| -> Vec<(String, String)> {
        entries(e, v)
            .into_iter()
            .map(|(k, v)| (k, text(e, &v)))
            .collect()
    };
    let (history, index) = Routers::of(e)
        .states
        .borrow()
        .get(&router)
        .and_then(|s| {
            s.history
                .as_ref()
                .map(|h| (h.entries().to_vec(), h.index()))
        })
        .unwrap_or_default();
    let (table, _) = table(e, router);
    e.untrack(|| {
        Some(RouterInfo {
            object_name: e
                .read_by_name(router, "objectName")
                .to_js_string()
                .to_string(),
            location: e.get(router, Router::LOCATION).unwrap_or_default(),
            pattern: e.get(router, Router::PATTERN).unwrap_or_default(),
            params: pairs(&e.read(router, Router::PARAMS.index)),
            search: pairs(&e.read(router, Router::SEARCH.index)),
            loading: e.get(router, Router::LOADING).unwrap_or(false),
            error: e.get(router, Router::ERROR).unwrap_or_default(),
            history,
            index,
            routes: table.patterns().map(ToString::to_string).collect(),
        })
    })
}

/// A link is a link to assistive technologies unless its author says what
/// else it is.
fn default_role(engine: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    let att = engine.attached_object(obj, &MetaRef::Static(Accessible::static_meta()))?;
    let role = AccessibleAttached::ROLE.index;
    if is_unset(engine, att, role) {
        engine.write_derived(att, role, Value::Int(Role::Link.qt_value()))?;
    }
    Ok(())
}

pub(crate) fn register(engine: &Engine) {
    engine.register_module(ljos_engine::module!("Ljos" 1.0 => [Router, Route, Outlet, Link]));
    register_accessible_defaults(engine, MetaRef::Static(Link::static_meta()), default_role);
    let _ = ObjectFlags::COMPLETED;
}
