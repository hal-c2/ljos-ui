//! A copy of a script's data that runs none of the script's code to take.
//!
//! A check that runs one piece of code two ways and compares what each
//! gave must not let the comparing do anything itself: a getter read on
//! the way, or a proxy's trap, would run the script once more after both
//! runs had had their effects, and whatever it threw would be reported as
//! the script's own fault. So this copy reads own data properties only,
//! and gives up where it would have to run anything.

use rquickjs::{Object, Value, qjs};

use super::{
    JS_CLASS_ARRAY, JS_CLASS_OBJECT, OwnNames, Scope, color_channel, object_address, wrapper_id,
};
use crate::{JsValue, ValueKind};

/// How many values one snapshot holds at most before it gives up: a check
/// compares what an expression gave, and a value bigger than this is not
/// one it can afford to compare on every run.
pub const SNAPSHOT_VALUES: usize = 4096;

/// How deep one snapshot goes into the script's objects before it gives
/// up: each level is a native frame, and the values a check compares are
/// rows and records, not chains thousands deep that would run the stack
/// out on a small one.
pub const SNAPSHOT_DEPTH: usize = 64;

impl<'js> Scope<'js> {
    /// `v` as data, taken without running any script: arrays and plain
    /// objects (made by a literal or `Object.create(null)`) all the way
    /// down as [`JsValue::Array`]s and [`JsValue::Map`]s, colours and
    /// values of a defined kind as they cross, and the embedder's objects
    /// as themselves.
    ///
    /// None when taking it would run a script's code (an accessor, a
    /// proxy's trap), when what it holds is not data (a function, a Date,
    /// an instance of a class), when it holds a cycle, when it has more
    /// than [`SNAPSHOT_VALUES`] values in all, or when its objects lie more
    /// than [`SNAPSHOT_DEPTH`] deep.
    pub fn snapshot(&self, v: &JsValue) -> Option<JsValue> {
        let mut left = SNAPSHOT_VALUES;
        self.snapshot_of(v, &mut Vec::new(), &mut left)
    }

    fn snapshot_of(
        &self,
        v: &JsValue,
        within: &mut Vec<usize>,
        left: &mut usize,
    ) -> Option<JsValue> {
        *left = left.checked_sub(1)?;
        let each = |items: &[JsValue], within: &mut Vec<usize>, left: &mut usize| {
            items
                .iter()
                .map(|i| self.snapshot_of(i, within, left))
                .collect::<Option<Vec<_>>>()
        };
        Some(match v {
            JsValue::Array(items) => JsValue::Array(each(items, within, left)?),
            JsValue::Typed(kind, fields) => JsValue::Typed(*kind, each(fields, within, left)?),
            JsValue::Map(fields) => {
                let mut out = Vec::with_capacity(fields.len());
                for (k, v) in fields {
                    out.push((k.clone(), self.snapshot_of(v, within, left)?));
                }
                JsValue::Map(out)
            }
            JsValue::Handle(r) => {
                if let Some(items) = r.pending_items() {
                    return Some(JsValue::Array(each(&items, within, left)?));
                }
                // The handle itself was counted above; what it holds is
                // counted as it is read.
                *left += 1;
                let value = self.restore(r).ok()?;
                return self.snapshot_value(&value, within, left);
            }
            other => other.clone(),
        })
    }

    fn snapshot_value(
        &self,
        v: &Value<'js>,
        within: &mut Vec<usize>,
        left: &mut usize,
    ) -> Option<JsValue> {
        *left = left.checked_sub(1)?;
        if !v.is_object() {
            // A string, a number, a boolean, null or undefined: reading
            // one runs nothing.
            return self.from_value(v).ok();
        }
        if v.is_proxy() || v.is_function() {
            return None;
        }
        let o = v.as_object()?;
        // SAFETY: the class is this runtime's, and `o` is live.
        if let Some(id) = unsafe { wrapper_id(self.state.wrapper_class, o.as_raw()) } {
            return Some(JsValue::Object(id));
        }
        if let Some(list) = self.live_list_of(v) {
            return Some(list);
        }
        let address = object_address(v)?;
        if within.contains(&address) || within.len() >= SNAPSHOT_DEPTH {
            return None;
        }
        // SAFETY: `v` holds the live object; the class only reads its
        // header.
        let class = unsafe { qjs::JS_GetClassID(v.as_raw()) };
        within.push(address);
        let out = match class {
            JS_CLASS_ARRAY => self.snapshot_array(v, within, left),
            JS_CLASS_OBJECT => self.snapshot_object(o, within, left),
            // A Date, a Map, a typed array, a class's own kind of object:
            // what it holds sits behind its methods, not in data.
            _ => None,
        };
        within.pop();
        out
    }

    fn snapshot_array(
        &self,
        v: &Value<'js>,
        within: &mut Vec<usize>,
        left: &mut usize,
    ) -> Option<JsValue> {
        // An array's `length` is its own data, never an accessor.
        let len = v.as_array()?.len();
        if len > *left {
            return None;
        }
        let ctx = self.ctx.as_raw().as_ptr();
        let mut out = Vec::with_capacity(len);
        for i in 0..len {
            // SAFETY: the context is entered; the atom is freed once read.
            let item = unsafe {
                let atom = qjs::JS_NewAtomUInt32(ctx, i as u32);
                let item = self.own_data(v.as_raw(), atom);
                qjs::JS_FreeAtom(ctx, atom);
                item
            }?;
            out.push(match item {
                Some(item) => self.snapshot_value(&item, within, left)?,
                // A hole reads as undefined, and costs a value as one
                // does: an array of holes is as long to compare.
                None => {
                    *left = left.checked_sub(1)?;
                    JsValue::Undefined
                }
            });
        }
        Some(JsValue::Array(out))
    }

    fn snapshot_object(
        &self,
        o: &Object<'js>,
        within: &mut Vec<usize>,
        left: &mut usize,
    ) -> Option<JsValue> {
        let ctx = self.ctx.as_raw().as_ptr();
        let raw = o.as_raw();
        // SAFETY: the context is entered and `raw` is an ordinary object;
        // both prototypes are freed once compared.
        let plain = unsafe {
            let proto = qjs::JS_GetPrototype(ctx, raw);
            let object = qjs::JS_GetClassProto(ctx, JS_CLASS_OBJECT);
            let tag = qjs::JS_VALUE_GET_TAG(proto);
            let plain = tag == qjs::JS_TAG_NULL
                || (tag == qjs::JS_TAG_OBJECT
                    && qjs::JS_VALUE_GET_PTR(proto) == qjs::JS_VALUE_GET_PTR(object));
            qjs::JS_FreeValue(ctx, proto);
            qjs::JS_FreeValue(ctx, object);
            plain
        };
        // Every own field must be data either way: a colour or a value of
        // a defined kind is read off its fields below.
        let fields = self.own_fields(raw, *left)?;
        if !plain {
            return self.snapshot_by_prototype(o, within, left);
        }
        let mut out = Vec::with_capacity(fields.len());
        for (k, v) in fields {
            out.push((k, self.snapshot_value(&v, within, left)?));
        }
        Some(JsValue::Map(out))
    }

    /// `o` when its prototype makes it a colour or a value of a defined
    /// kind, read as the readers values cross by read it, except that a
    /// field must be `o`'s own data: those readers ask JS for each field,
    /// which runs a getter a script put on the object or its prototype.
    /// Each field of a kind is a value of the snapshot's, charged and
    /// taken as any other.
    fn snapshot_by_prototype(
        &self,
        o: &Object<'js>,
        within: &mut Vec<usize>,
        left: &mut usize,
    ) -> Option<JsValue> {
        let proto_at = o
            .get_prototype()
            .and_then(|p| object_address(p.as_value()))?;
        let raw = o.as_raw();
        let color = self.state.color.borrow().as_ref().map(|f| f.proto_at);
        if color == Some(proto_at) {
            let mut out = [0u16; 4];
            for (slot, key) in out.iter_mut().zip(["r", "g", "b", "a"]) {
                *slot = color_channel(self.own_named(raw, key)??.as_number()?);
            }
            let valid = match self.own_named(raw, "valid")? {
                Some(v) => v.as_bool() != Some(false),
                None => true,
            };
            return Some(if valid {
                JsValue::Color(out)
            } else {
                JsValue::InvalidColor(out)
            });
        }
        let (index, names) = {
            let kinds = self.state.kinds.borrow();
            let i = kinds.iter().rposition(|k| k.proto_at == proto_at)?;
            (i, kinds[i].fields.clone())
        };
        if names.len() > *left {
            return None;
        }
        let mut fields = Vec::with_capacity(names.len());
        for name in names.iter() {
            let v = self.own_named(raw, name)??;
            // As the reader: without the fields it is just an object, and
            // an object of a class is not data.
            if v.is_undefined() {
                return None;
            }
            fields.push(self.snapshot_value(&v, within, left)?);
        }
        Some(JsValue::Typed(ValueKind(index as u32), fields))
    }

    /// [`Scope::own_data`] by name.
    fn own_named(&self, raw: qjs::JSValue, name: &str) -> Option<Option<Value<'js>>> {
        let ctx = self.ctx.as_raw().as_ptr();
        // SAFETY: the context is entered and `raw` is a live ordinary
        // object (a proxy never gets here); the atom is freed once read.
        unsafe {
            let atom = qjs::JS_NewAtomLen(ctx, name.as_ptr().cast(), name.len() as _);
            if atom == qjs::JS_ATOM_NULL {
                drop(self.ctx.catch());
                return None;
            }
            let v = self.own_data(raw, atom);
            qjs::JS_FreeAtom(ctx, atom);
            v
        }
    }

    /// The own enumerable string-keyed fields of `raw`, in the order a
    /// script sees them; None when one of them is an accessor, or when
    /// there are more than `left`, the values the snapshot has left: an
    /// object of a million keys is given up on before they are copied.
    fn own_fields(&self, raw: qjs::JSValue, left: usize) -> Option<Vec<(String, Value<'js>)>> {
        let ctx = self.ctx.as_raw().as_ptr();
        let flags = (qjs::JS_GPN_STRING_MASK | qjs::JS_GPN_ENUM_ONLY) as std::ffi::c_int;
        let mut names = OwnNames {
            ctx,
            tab: std::ptr::null_mut(),
            len: 0,
        };
        // SAFETY: the context is entered and `raw` is live; `names` frees
        // what is filled in.
        if unsafe { qjs::JS_GetOwnPropertyNames(ctx, &mut names.tab, &mut names.len, raw, flags) }
            < 0
        {
            drop(self.ctx.catch());
            return None;
        }
        if names.len as usize > left {
            return None;
        }
        let mut out = Vec::with_capacity(names.len as usize);
        for i in 0..names.len as usize {
            // SAFETY: `i` is within the table the engine filled in.
            let atom = unsafe { (*names.tab.add(i)).atom };
            // SAFETY: as above.
            let Some(value) = (unsafe { self.own_data(raw, atom) })? else {
                continue;
            };
            let mut n = 0;
            // SAFETY: as above; the C string is freed once copied.
            let key = unsafe {
                let p = qjs::JS_AtomToCStringLen(ctx, &mut n, atom);
                if p.is_null() {
                    drop(self.ctx.catch());
                    return None;
                }
                let bytes = std::slice::from_raw_parts(p.cast(), n as usize);
                let key = String::from_utf8_lossy(bytes).into_owned();
                qjs::JS_FreeCString(ctx, p);
                key
            };
            out.push((key, value));
        }
        Some(out)
    }

    /// The own property `atom` of `raw` when it holds data: `Some(None)`
    /// when there is none, None when it is an accessor or cannot be read.
    ///
    /// # Safety
    ///
    /// The context is entered, `raw` is a live ordinary object or array
    /// (not a proxy, whose trap would run) and `atom` is this context's.
    unsafe fn own_data(&self, raw: qjs::JSValue, atom: qjs::JSAtom) -> Option<Option<Value<'js>>> {
        let ctx = self.ctx.as_raw().as_ptr();
        let mut desc = std::mem::MaybeUninit::<qjs::JSPropertyDescriptor>::uninit();
        // SAFETY: as the caller promised; on success the descriptor's
        // three values are ours to free.
        let found = unsafe { qjs::JS_GetOwnProperty(ctx, desc.as_mut_ptr(), raw, atom) };
        if found < 0 {
            drop(self.ctx.catch());
            return None;
        }
        if found == 0 {
            return Some(None);
        }
        // SAFETY: the engine filled it in.
        let desc = unsafe { desc.assume_init() };
        let accessor = desc.flags as u32 & qjs::JS_PROP_GETSET != 0;
        // SAFETY: each value is freed once, the data one by the Value
        // made of it.
        let value = unsafe {
            qjs::JS_FreeValue(ctx, desc.getter);
            qjs::JS_FreeValue(ctx, desc.setter);
            Value::from_raw(self.ctx.clone(), desc.value)
        };
        (!accessor).then_some(Some(value))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use crate::{JsConfig, JsHost, JsValue, Slice};

    const LONG: Slice = Slice {
        soft: Duration::from_secs(5),
        hard: Duration::from_secs(20),
    };

    /// What `src` evaluates to, snapshotted, and how many times the
    /// script's getters ran while it was taken.
    fn snap(src: &str) -> (Option<JsValue>, f64) {
        let host = JsHost::new(JsConfig::default()).unwrap();
        host.enter("snapshot", LONG, |s| {
            s.eval::<(), _>("globalThis.reads = 0")?;
            let v = s.eval::<rquickjs::Value, _>(src)?;
            let v = s.from_value_kept(&v)?;
            let snap = s.snapshot(&v);
            let reads: f64 = s.eval("reads")?;
            Ok((snap, reads))
        })
        .unwrap()
    }

    #[test]
    fn plain_data_is_copied_all_the_way_down() {
        let (snap, _) = snap("({ a: 1, b: [2, 'x', { c: null }], d: Object.create(null) })");
        let Some(JsValue::Map(fields)) = snap else {
            panic!("{snap:?}");
        };
        let keys: Vec<_> = fields.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["a", "b", "d"]);
        assert!(matches!(&fields[1].1, JsValue::Array(items) if items.len() == 3));
    }

    /// The point of a snapshot: taking it runs none of the script.
    #[test]
    fn an_accessor_is_not_run_and_gives_nothing() {
        for src in [
            "({ get a() { reads++; return 1 } })",
            "[1, { get b() { reads++; throw new Error('read') } }]",
            "Object.defineProperty([], 0, { get() { reads++; return 1 }, enumerable: true })",
            "new Proxy({}, { ownKeys() { reads++; return [] } })",
            "[new Proxy([], { get() { reads++ } })]",
        ] {
            let (snap, reads) = snap(src);
            assert_eq!(snap, None, "{src}");
            assert_eq!(reads, 0.0, "{src} ran a getter");
        }
    }

    #[test]
    fn what_is_not_data_gives_nothing() {
        for src in [
            "(() => { const a = [1]; a.push(a); return a })()",
            "({ f() {} })",
            "[new Date(0)]",
            "new (class Point { constructor() { this.x = 1 } })()",
            "Array.from({ length: 5000 }, (_, i) => i)",
            "(() => { let a = []; for (let i = 0; i < 2000; i++) a = [a]; return a })()",
        ] {
            assert_eq!(snap(src).0, None, "{src}");
        }
    }

    /// [`snap`], with a kind of value whose prototype the script sees as
    /// `P` and whose `make` it sees as `make`.
    fn snap_kind(src: &str) -> (Option<JsValue>, f64, crate::ValueKind) {
        let host = JsHost::new(JsConfig::default()).unwrap();
        let kind = host
            .define_value_kind(
                "(() => { const P = {}; globalThis.P = P; \
                 const make = (x, y) => Object.freeze(Object.assign(Object.create(P), { x, y })); \
                 globalThis.make = make; \
                 return { make, proto: P, fields: ['x', 'y'] } })()",
            )
            .unwrap();
        let (snap, reads) = host
            .enter("snapshot", LONG, |s| {
                s.eval::<(), _>("globalThis.reads = 0")?;
                let v = s.eval::<rquickjs::Value, _>(src)?;
                let v = s.from_value_kept(&v)?;
                let snap = s.snapshot(&v);
                let reads: f64 = s.eval("reads")?;
                Ok((snap, reads))
            })
            .unwrap();
        (snap, reads, kind)
    }

    #[test]
    fn a_value_of_a_kind_is_copied_with_its_fields() {
        let (snap, _, kind) = snap_kind("[make(1, [2, 3])]");
        assert_eq!(
            snap,
            Some(JsValue::Array(vec![JsValue::Typed(
                kind,
                vec![
                    JsValue::Number(1.0),
                    JsValue::Array(vec![JsValue::Number(2.0), JsValue::Number(3.0)]),
                ],
            )]))
        );
    }

    /// A value of a kind is read off its own data fields only: one built
    /// on the kind's prototype by hand, with a getter where a field would
    /// be, runs nothing.
    #[test]
    fn a_getter_where_a_kind_has_a_field_is_not_run() {
        for src in [
            // Not enumerable, so not among the fields checked as data.
            "[Object.defineProperty(Object.assign(Object.create(P), { y: 2 }), 'x', \
             { get() { reads++; return 1 } })]",
            // On the prototype, where a read of the field finds it.
            "[(Object.defineProperty(P, 'y', { get() { reads++; return 2 } }), \
             Object.assign(Object.create(P), { x: 1 }))]",
            // Inside a field.
            "[make(1, { get z() { reads++; return 3 } })]",
        ] {
            let (snap, reads, _) = snap_kind(src);
            assert_eq!(snap, None, "{src}");
            assert_eq!(reads, 0.0, "{src} ran a getter");
        }
    }

    /// What a kind's fields hold counts toward the snapshot's values, as
    /// does each hole, and an object's keys before any is copied.
    #[test]
    fn every_value_counts_toward_the_budget() {
        for src in [
            "[make(1, Array.from({ length: 5000 }, (_, i) => i))]",
            "Array.from({ length: 4 }, () => new Array(4000))",
            "Object.fromEntries(Array.from({ length: 5000 }, (_, i) => ['k' + i, i]))",
        ] {
            assert_eq!(snap_kind(src).0, None, "{src}");
        }
        assert!(
            snap("Array.from({ length: 2 }, () => new Array(2000))")
                .0
                .is_some()
        );
    }

    #[test]
    fn a_hole_reads_as_undefined() {
        let (snap, _) = snap("[1, , 3]");
        assert_eq!(
            snap,
            Some(JsValue::Array(vec![
                JsValue::Number(1.0),
                JsValue::Undefined,
                JsValue::Number(3.0),
            ]))
        );
    }
}
