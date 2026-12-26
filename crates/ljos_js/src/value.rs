use std::sync::{Arc, Mutex, OnceLock, Weak};

/// The engine-neutral value that crosses the Rust/JS boundary.
///
/// This is deliberately small. The Engine's own `Value` maps onto it. JS
/// values with identity that are not host objects (functions, plain objects)
/// cross as a [`JsRef`]; value types such as `point` go into JS as a
/// [`JsValue::Map`] (a fresh plain object) unless the embedder has said how
/// they look ([`JsValue::Typed`]). A colour compares by value in QML and
/// every embedder has it, so it has a variant of its own.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum JsValue {
    #[default]
    Undefined,
    Null,
    Bool(bool),
    /// A number. A whole one a script holds as an int; [`JsValue::Double`]
    /// is the other kind.
    Number(f64),
    /// A whole number that fits an int but is held as a double: what a
    /// script reads of a `real` property, and what it works out from one.
    /// JavaScript cannot tell the two apart, and Qt can: a string property
    /// given the double 1000000 reads `1e+06`. Made with
    /// [`JsValue::double`], which leaves every other number a `Number`.
    Double(f64),
    String(String),
    Array(Vec<JsValue>),
    /// Handle of an Engine object. JS sees the cached wrapper for it.
    Object(u64),
    /// A JS value kept alive on the Rust side: a function, a plain object.
    Handle(JsRef),
    /// Into JS only: a new plain object with these fields, in order.
    Map(Vec<(String, JsValue)>),
    /// The list the property `prop` of the Engine object `obj` holds, as
    /// a script reads it: a list object whose length and entries are the
    /// property's whenever they are read ([`crate::HostObjects::list_len`]).
    /// A new object each time it crosses into JS; what comes back of one,
    /// unless Rust holds that object ([`JsRef::list`]).
    LiveList {
        obj: u64,
        prop: u32,
    },
    /// A colour: red, green, blue and alpha, 16 bits each, not
    /// premultiplied. JS sees one frozen object per distinct colour, so two
    /// equal colours are `===` there as well.
    Color([u16; 4]),
    /// An invalid colour (one never given) with these channels: `valid`
    /// is false, and it is a different object from any valid colour.
    InvalidColor([u16; 4]),
    /// A value of a kind the embedder defined
    /// ([`crate::JsHost::define_value_kind`]): what its fields hold, in the
    /// kind's order. What JS sees of it is the kind's business; a kind that
    /// keeps one object per distinct value makes equal values `===`.
    Typed(ValueKind, Vec<JsValue>),
}

impl JsValue {
    /// The double `n`: a [`JsValue::Double`] when an int could hold it too.
    #[inline]
    pub fn double(n: f64) -> Self {
        if is_int(n) {
            JsValue::Double(n)
        } else {
            JsValue::Number(n)
        }
    }

    /// The number this is, however it is held.
    #[inline]
    pub fn as_number(&self) -> Option<f64> {
        match *self {
            JsValue::Number(n) | JsValue::Double(n) => Some(n),
            _ => None,
        }
    }
}

/// Whether an int holds `n` as it is: whole, 32 bits, and not `-0`.
#[inline]
#[allow(clippy::float_cmp)]
pub(crate) fn is_int(n: f64) -> bool {
    n == f64::from(n as i32) && !(n == 0.0 && n.is_sign_negative())
}

/// Names a kind of value defined with [`crate::JsHost::define_value_kind`].
/// It only means something to the host that gave it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ValueKind(pub(crate) u32);

impl ValueKind {
    /// The kind a host defined after `index` others. An embedder that
    /// defines its kinds in a fixed order can name them as constants and
    /// check them against what the host returns.
    pub const fn nth(index: u32) -> Self {
        ValueKind(index)
    }

    /// The kinds of one host are numbered from zero in the order they were
    /// defined, so an embedder can keep a table beside them.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// A strong reference to a JS value held by Rust (a function given to
/// `connect`, the object or array behind a `var` property).
///
/// It is `Send + Sync` so it can live inside values that cross threads, but
/// it only means something to the host that made it. Dropping the last clone
/// queues the slot for release; the host frees it the next time it runs, so
/// a drop never touches the JS heap directly (it may happen anywhere,
/// including after the host is gone).
///
/// The host gives one reference per JS object for as long as one is held,
/// so two references are equal exactly when they are the same JS object.
///
/// An array can also be made on the Rust side ([`JsRef::array`]) before any
/// script has seen it: it becomes a JS array the first time a script gets
/// it, and is that array from then on. An embedder whose values are arrays
/// that no script reads never starts a JS host for them.
#[derive(Clone)]
pub struct JsRef(Arc<RefSlot>);

pub(crate) struct RefSlot {
    /// Where the value is in the host's table, once it is in the JS heap.
    live: OnceLock<Live>,
    /// What a value made on the Rust side holds until a script gets it.
    pending: Mutex<Option<Pending>>,
    array: bool,
    date: bool,
    /// What [`JsRef::array_of_kind`] was given.
    kind: Option<Arc<str>>,
    /// What [`JsRef::list`] was given.
    list: Option<(u64, u32)>,
}

/// What a [`JsRef`] made on the Rust side becomes in JS.
pub(crate) enum Pending {
    Array(Vec<JsValue>),
    Object(Vec<(String, JsValue)>),
    /// The list object of [`JsRef::list`], which says itself what it names.
    List,
    Date(DateAt),
}

/// The time of a Date made on the Rust side ([`JsRef::date`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DateAt {
    /// Milliseconds since 1970 in UTC; NaN is the Invalid Date.
    Utc(f64),
    /// `ms` after the start of a day where the program runs. JavaScript
    /// works out when that is, as it does for `new Date(y, m, d)`.
    Local {
        year: i32,
        /// 1 to 12.
        month: u32,
        day: u32,
        ms: u32,
    },
}

struct Live {
    key: u64,
    release: Arc<Mutex<Vec<u64>>>,
}

impl Drop for RefSlot {
    fn drop(&mut self) {
        let Some(live) = self.live.get() else {
            return;
        };
        // A poisoned queue only happens after a panic elsewhere; leaking the
        // slot until the host drops is the safe outcome then.
        if let Ok(mut q) = live.release.lock() {
            q.push(live.key);
        }
    }
}

/// A [`JsRef`] that does not keep the value alive, for the host's table of
/// the references it has given out.
pub(crate) struct WeakRef(Weak<RefSlot>);

impl WeakRef {
    pub(crate) fn upgrade(&self) -> Option<JsRef> {
        self.0.upgrade().map(JsRef)
    }
}

impl JsRef {
    pub(crate) fn new(key: u64, release: Arc<Mutex<Vec<u64>>>, array: bool, date: bool) -> Self {
        let live = OnceLock::new();
        let _ = live.set(Live { key, release });
        Self(Arc::new(RefSlot {
            live,
            pending: Mutex::new(None),
            array,
            date,
            kind: None,
            list: None,
        }))
    }

    /// An array of `items` that no script has seen yet. It has an identity
    /// already: every clone is the same array, in Rust and later in JS.
    pub fn array(items: Vec<JsValue>) -> Self {
        Self(Arc::new(RefSlot {
            live: OnceLock::new(),
            pending: Mutex::new(Some(Pending::Array(items))),
            array: true,
            date: false,
            kind: None,
            list: None,
        }))
    }

    /// A Date that no script has seen yet: as [`JsRef::array`], every clone
    /// is the same object.
    pub fn date(at: DateAt) -> Self {
        Self(Arc::new(RefSlot {
            live: OnceLock::new(),
            pending: Mutex::new(Some(Pending::Date(at))),
            array: false,
            date: true,
            kind: None,
            list: None,
        }))
    }

    /// [`JsRef::array`], which once it is made in JS is handed with `kind`
    /// to the global function `__ljos_arrayMade(array, kind)`, if a host
    /// defined one, and is what that returns: the host's kind of array, as
    /// a copy of a typed list is one that makes entries of its type.
    pub fn array_of_kind(items: Vec<JsValue>, kind: &str) -> Self {
        Self(Arc::new(RefSlot {
            live: OnceLock::new(),
            pending: Mutex::new(Some(Pending::Array(items))),
            array: true,
            date: false,
            kind: Some(kind.into()),
            list: None,
        }))
    }

    /// A plain object with these fields, in order, that no script has seen
    /// yet: as [`JsRef::array`], every clone is the same object.
    pub fn object(fields: Vec<(String, JsValue)>) -> Self {
        Self(Arc::new(RefSlot {
            live: OnceLock::new(),
            pending: Mutex::new(Some(Pending::Object(fields))),
            array: false,
            date: false,
            kind: None,
            list: None,
        }))
    }

    /// The list the property `prop` of the Engine object `obj` holds, held
    /// itself and not as the entries it has now: in JS it is the list
    /// object the host answers for it ([`crate::HostObjects::held_list`]),
    /// made when a script first gets it. It does not keep `obj` alive.
    pub fn list(obj: u64, prop: u32) -> Self {
        Self(Arc::new(RefSlot {
            live: OnceLock::new(),
            pending: Mutex::new(Some(Pending::List)),
            array: false,
            date: false,
            kind: None,
            list: Some((obj, prop)),
        }))
    }

    /// The object and the property of a [`JsRef::list`], in JS or not yet.
    pub fn as_list(&self) -> Option<(u64, u32)> {
        self.0.list
    }

    /// Whether this is a JS array (and not a proxy of one): what a script
    /// changes in place, and what Rust reads with `Scope::array_items`.
    pub fn is_array(&self) -> bool {
        self.0.array
    }

    /// Whether this is a Date (and not a proxy of one).
    pub fn is_date(&self) -> bool {
        self.0.date
    }

    /// The kind of array this is to the host ([`JsRef::array_of_kind`]).
    pub fn kind(&self) -> Option<&str> {
        self.0.kind.as_deref()
    }

    /// The entries of an array no script has seen yet; `None` once one
    /// has, because the script may have changed it since.
    pub fn pending_items(&self) -> Option<Vec<JsValue>> {
        if self.0.live.get().is_some() {
            return None;
        }
        match self.0.pending.lock().ok()?.as_ref()? {
            Pending::Array(items) => Some(items.clone()),
            Pending::Object(_) | Pending::List | Pending::Date(_) => None,
        }
    }

    /// [`JsRef::pending_items`] without the copy: `f` sees the entries of
    /// an array no script has seen yet.
    pub fn with_pending<R>(&self, f: impl FnOnce(&[JsValue]) -> R) -> Option<R> {
        if self.0.live.get().is_some() {
            return None;
        }
        match self.0.pending.lock().ok()?.as_ref()? {
            Pending::Array(items) => Some(f(items)),
            Pending::Object(_) | Pending::List | Pending::Date(_) => None,
        }
    }

    pub(crate) fn key(&self) -> Option<u64> {
        self.0.live.get().map(|l| l.key)
    }

    /// The references in what this one is to be made from, through the
    /// lists, maps and typed values between, put on `out` with nothing
    /// made. An entry looked at costs `left` one; false when that ran out
    /// first.
    pub(crate) fn pending_refs(&self, left: &mut usize, out: &mut Vec<JsRef>) -> bool {
        let Ok(pending) = self.0.pending.lock() else {
            return true;
        };
        let first: Box<dyn Iterator<Item = &JsValue> + '_> = match pending.as_ref() {
            Some(Pending::Array(items)) => Box::new(items.iter()),
            Some(Pending::Object(fields)) => Box::new(fields.iter().map(|(_, v)| v)),
            Some(Pending::List | Pending::Date(_)) | None => return true,
        };
        let mut open = vec![first];
        while let Some(rest) = open.last_mut() {
            let Some(v) = rest.next() else {
                open.pop();
                continue;
            };
            if *left == 0 {
                return false;
            }
            *left -= 1;
            match v {
                JsValue::Handle(r) => out.push(r.clone()),
                JsValue::Array(items) | JsValue::Typed(_, items) => {
                    open.push(Box::new(items.iter()));
                }
                JsValue::Map(fields) => open.push(Box::new(fields.iter().map(|(_, v)| v))),
                _ => {}
            }
        }
        true
    }

    /// Takes what to build the JS value from.
    pub(crate) fn take_pending(&self) -> Option<Pending> {
        self.0.pending.lock().ok()?.take()
    }

    /// Puts back what [`JsRef::take_pending`] took, when the array could
    /// not be built after all.
    pub(crate) fn restore_pending(&self, items: Pending) {
        if let Ok(mut p) = self.0.pending.lock() {
            *p = Some(items);
        }
    }

    pub(crate) fn set_live(&self, key: u64, release: Arc<Mutex<Vec<u64>>>) {
        let _ = self.0.live.set(Live { key, release });
    }

    pub(crate) fn downgrade(&self) -> WeakRef {
        WeakRef(Arc::downgrade(&self.0))
    }

    /// Whether both are the same reference, which is whether they are the
    /// same JS value.
    pub fn ptr_eq(a: &JsRef, b: &JsRef) -> bool {
        Arc::ptr_eq(&a.0, &b.0)
    }

    /// A number unique among the live refs, for hashing and debugging. It
    /// stays what it is when an array made in Rust reaches the JS heap.
    pub fn id(&self) -> u64 {
        Arc::as_ptr(&self.0) as usize as u64
    }
}

impl PartialEq for JsRef {
    fn eq(&self, other: &Self) -> bool {
        JsRef::ptr_eq(self, other)
    }
}

impl std::fmt::Debug for JsRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.key() {
            Some(key) => write!(f, "JsRef({key:#x})"),
            None => f.write_str("JsRef(not in JS yet)"),
        }
    }
}

impl From<bool> for JsValue {
    fn from(v: bool) -> Self {
        Self::Bool(v)
    }
}

impl From<f64> for JsValue {
    fn from(v: f64) -> Self {
        Self::Number(v)
    }
}

impl From<i32> for JsValue {
    fn from(v: i32) -> Self {
        Self::Number(f64::from(v))
    }
}

impl From<&str> for JsValue {
    fn from(v: &str) -> Self {
        Self::String(v.to_owned())
    }
}

impl From<String> for JsValue {
    fn from(v: String) -> Self {
        Self::String(v)
    }
}

impl<T: Into<JsValue>> From<Vec<T>> for JsValue {
    fn from(v: Vec<T>) -> Self {
        Self::Array(v.into_iter().map(Into::into).collect())
    }
}
