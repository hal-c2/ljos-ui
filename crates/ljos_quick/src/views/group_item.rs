//! What `DelegateModelGroup.get(index)` gives: the item at a place of a
//! group (doc.qt.io/qt-6/qml-qtqml-models-delegatemodelgroup.html). It
//! follows the item wherever it goes, and is in no group once the item is
//! gone. Read on qml6 of Qt 6.11.2, but for the two notes below.
//!
//! In Qt a value written on a role of its `model` goes nowhere; here it is
//! written to the model, as one a delegate writes is. And some calls keep
//! the item in `persistedItems` for good there, `remove` of another row
//! among them; here an item is in the groups it was put in.

use std::cell::RefCell;
use std::rc::Rc;

use ljos_engine::{Cx, Engine, EngineError, ItemModel, LjosObject, ObjectId, Value, ljos_impl};

use super::delegate_groups::{GroupState, index_of, strings_of};
use super::models::DelegateModel;

/// The native end of the items: what they ask of, by their DelegateModel
/// and the key they have there. One per engine, made with the first item.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "DelegateModelItems", uncreatable)]
pub struct DelegateModelItems {}

#[ljos_impl]
impl DelegateModelItems {
    #[ljos(invokable)]
    fn groups(cx: &Cx, of: Value, key: f64) -> Value {
        item(cx.engine, &of).map_or_else(
            || Value::list(Vec::new()),
            |s| s.place_of(key as u64).unwrap_or_default().groups_value(),
        )
    }

    #[ljos(invokable, name = "setGroups")]
    fn set_groups(cx: &Cx, of: Value, key: f64, names: Value) {
        if let Some(s) = item(cx.engine, &of) {
            s.set_groups_of(cx.engine, key as u64, strings_of(cx.engine, &names));
        }
    }

    #[ljos(invokable)]
    fn unresolved(cx: &Cx, of: Value, key: f64) -> bool {
        item(cx.engine, &of)
            .and_then(|s| s.place_of(key as u64))
            .is_some_and(|p| p.unresolved)
    }

    #[ljos(invokable, name = "isIn")]
    fn is_in(cx: &Cx, of: Value, key: f64, group: String) -> bool {
        item(cx.engine, &of).is_some_and(|s| s.is_in(key as u64, &group))
    }

    #[ljos(invokable, name = "setIn")]
    fn set_in(cx: &Cx, of: Value, key: f64, group: String, member: bool) {
        if let Some(s) = item(cx.engine, &of) {
            s.set_in_group(cx.engine, key as u64, &group, member);
        }
    }

    #[ljos(invokable, name = "indexIn")]
    fn index_in(cx: &Cx, of: Value, key: f64, group: String) -> i32 {
        item(cx.engine, &of).map_or(0, |s| s.index_in(key as u64, &group))
    }

    #[ljos(invokable, name = "modelRow")]
    fn model_row(cx: &Cx, of: Value, key: f64) -> i32 {
        item(cx.engine, &of).map_or(-1, |s| s.model_row(key as u64))
    }

    #[ljos(invokable, name = "modelData")]
    fn model_data(cx: &Cx, of: Value, key: f64) -> Value {
        item(cx.engine, &of).map_or(Value::Undefined, |s| s.model_data_of(cx.engine, key as u64))
    }

    /// The names the item's `model` has: the model's roles, or the members
    /// of a row that is a script's object, as in a delegate.
    #[ljos(invokable)]
    fn roles(cx: &Cx, of: Value, key: f64) -> Value {
        let e = cx.engine;
        let Some(s) = item(e, &of) else {
            return Value::list(Vec::new());
        };
        let mut names: Vec<String> = s.role_names().iter().map(ToString::to_string).collect();
        if names.is_empty() {
            let row = e.js_object_entries(&s.model_data_of(e, key as u64));
            names = row.into_iter().map(|(name, _)| name).collect();
        }
        Value::list(names.into_iter().map(Value::string).collect())
    }

    #[ljos(invokable)]
    fn role(cx: &Cx, of: Value, key: f64, role: String) -> Value {
        let (e, key) = (cx.engine, key as u64);
        let Some(s) = item(e, &of) else {
            return Value::Undefined;
        };
        match s.role_of(e, key, &role) {
            Value::Undefined => e
                .js_member(&s.model_data_of(e, key), &role)
                .unwrap_or_default(),
            v => v,
        }
    }

    #[ljos(invokable, name = "setRole")]
    fn set_role(cx: &Cx, of: Value, key: f64, role: String, value: Value) {
        if let Some(s) = item(cx.engine, &of) {
            s.set_role_of(cx.engine, key as u64, &role, &value);
        }
    }
}

/// The groups of the DelegateModel `of`, while there is one.
fn item(e: &Engine, of: &Value) -> Option<Rc<GroupState>> {
    let dm = of.as_object().filter(|o| e.is_alive(*o))?;
    e.with(dm, |m: &DelegateModel| m.groups_state.clone()).ok()
}

/// The members are the class's, as in Qt: an item has no keys of its own.
/// A class is made for each set of groups and each set of roles.
const MAKER: &str = r#"(function (items) {
  const at = new WeakMap(), classes = new Map();
  function define(on, name, get, set) {
    if (Object.hasOwn(on, name)) return;
    Object.defineProperty(on, name, { enumerable: true, configurable: true,
      get() { const i = at.get(this); return i && get(i.of, i.key) },
      set(v) { const i = at.get(this); if (i && set) set(i.of, i.key, v) } });
  }
  function make(kind, names, of, key) {
    const known = kind.name + JSON.stringify(names);
    let proto = classes.get(known);
    if (proto === undefined) {
      proto = {};
      kind(proto, names);
      classes.set(known, proto);
    }
    const made = Object.create(proto);
    at.set(made, { of: of, key: key });
    return made;
  }
  function row(proto, roles) {
    define(proto, "index", (of, key) => items.modelRow(of, key));
    define(proto, "hasModelChildren", () => false);
    define(proto, "modelData", (of, key) => items.modelData(of, key));
    for (const r of roles)
      define(proto, r, (of, key) => items.role(of, key, r),
        (of, key, v) => items.setRole(of, key, r, v));
  }
  function item(proto, groups) {
    define(proto, "model", (of, key) => make(row, Array.from(items.roles(of, key)), of, key));
    define(proto, "groups", (of, key) => items.groups(of, key),
      (of, key, v) => items.setGroups(of, key, v));
    define(proto, "isUnresolved", (of, key) => items.unresolved(of, key));
    for (const g of groups) {
      define(proto, "in" + g.charAt(0).toUpperCase() + g.slice(1),
        (of, key) => items.isIn(of, key, g), (of, key, v) => items.setIn(of, key, g, !!v));
      define(proto, g + "Index", (of, key) => items.indexIn(of, key, g));
    }
  }
  return function (of, key, groups) { return make(item, Array.from(groups), of, key) };
})"#;

/// Makes an item of its DelegateModel, its key and the group names there.
#[derive(Default)]
struct Maker(RefCell<Option<Value>>);

fn maker(e: &Engine) -> Result<Value, EngineError> {
    let cache = e.extension::<Maker>();
    if let Some(made) = cache.0.borrow().clone() {
        return Ok(made);
    }
    let helper = e.create_native_incomplete(DelegateModelItems {}, None)?;
    let made = e.eval_js(MAKER).and_then(|install| {
        e.try_call_js(&install, &[Value::Object(helper)])
            .map_err(|err| EngineError::Invoke(err.to_string()))
    });
    match &made {
        Ok(made) => *cache.0.borrow_mut() = Some(made.clone()),
        // One no maker holds would only be left over.
        Err(_) => {
            e.destroy_now(helper);
        }
    }
    made
}

/// `get(index)` of the group `group`, named `name`, of the DelegateModel
/// `dm`.
pub(crate) fn get(
    e: &Engine,
    dm: ObjectId,
    state: &GroupState,
    (group, name): (ObjectId, &str),
    index: &Value,
) -> Result<Value, EngineError> {
    // A script's missing argument reaches a native method as `undefined`.
    if matches!(index, Value::Undefined) {
        return Err(EngineError::Js("Insufficient arguments".to_owned()));
    }
    // A number as a script makes an integer of one.
    let index = index_of(index).unwrap_or_else(|| i64::from(index.to_number() as i32));
    let Some(key) = state.key_at(name, index) else {
        // A group the DelegateModel made is not in any file.
        let (at, ty) = match e.declared_at(group) {
            Some(at) => (Some(at), e.warning_type_name(group, "DelegateModelGroup")),
            None => {
                let ty = e.warning_type_name(dm, "DelegateModel");
                let ty = format!("{ty} (parent or ancestor of DelegateModelGroup)");
                (e.declared_at(dm), ty)
            }
        };
        let at = at.unwrap_or_default();
        e.warn(format!("{at}QML {ty}: get: index out of range"));
        return Ok(Value::Undefined);
    };
    let names = state.group_names().into_iter().map(Value::string);
    let args = [
        Value::Object(dm),
        Value::Real(key as f64),
        Value::list(names.collect()),
    ];
    e.try_call_js(&maker(e)?, &args)
        .map_err(|err| EngineError::Invoke(err.to_string()))
}
