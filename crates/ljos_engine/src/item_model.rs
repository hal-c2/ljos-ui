//! The functions every item model of Qt has (`QAbstractItemModel`), for
//! the models here whose rows are a list: `ListModel` and
//! `SortFilterProxyModel`. Measured on qml6 of Qt 6.11.2.
//!
//! An item is named by a model index
//! ([`make_index`](crate::item_selection::make_index)). A role is named
//! by its number, as Qt has it, which is its place among the model's
//! roles, or by its name, since a script has no way to learn the number.
//!
//! A script's missing argument reaches a native method as `undefined`, so
//! one that is written out as `undefined` counts as left out too.

use alloc::borrow::ToOwned;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::atom::Atom;
use crate::cx::Cx;
use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::ObjectId;
use crate::item_selection::{invalid_index, make_index};
use crate::model::ItemModel;
use crate::text_match::{TextMatch, flag};
use crate::value::Value;

/// `Qt.ItemIsSelectable | Qt.ItemIsEnabled`, which an item of the model is.
const ITEM_FLAGS: i32 = 33;
/// `Qt.ItemNeverHasChildren`, which a list says of any index.
const NO_CHILDREN: i32 = 128;

/// What a script calls a list-like item model's functions on.
pub(crate) struct Items<'a> {
    engine: &'a Engine,
    me: ObjectId,
    rows: Rc<dyn ItemModel>,
    /// Asks its source about an item, so it says when an index is not
    /// one of its own.
    proxy: bool,
}

/// What an index argument names.
#[derive(Clone, Copy, PartialEq)]
enum At {
    /// No item: the level the rows are on.
    Top,
    Row(i32),
    /// An item of another model, given to a proxy.
    Wrong,
}

/// A valid model index, read.
#[derive(Clone, Copy)]
struct Named {
    row: i32,
    model: Option<ObjectId>,
}

fn needed() -> EngineError {
    EngineError::Js("Insufficient arguments".to_owned())
}

/// The error for a call no overload of a function takes; `candidates` are
/// its overloads as Qt lists them.
fn no_overload(candidates: &[&str]) -> EngineError {
    let mut text = String::from("Unable to determine callable overload.  Candidates are:");
    for c in candidates {
        text.push_str("\n    ");
        text.push_str(c);
    }
    EngineError::Js(text)
}

/// The index `v` is; `None` for the invalid one.
fn read_index(engine: &Engine, v: &Value) -> Result<Option<Named>, EngineError> {
    let member = |name| engine.js_member(v, name);
    // A script's `{ row, column, valid }` is no index.
    let (Some(valid), Some(_)) = (member("valid"), member("internalId")) else {
        return Err(EngineError::IncompatibleArguments);
    };
    Ok(valid.to_boolean().then(|| Named {
        row: member("row").map_or(-1, |v| v.to_number() as i32),
        model: member("model").and_then(|m| m.as_object()),
    }))
}

fn int(v: &Value) -> i32 {
    v.to_number() as i32
}

impl<'a> Items<'a> {
    pub(crate) fn of(cx: &Cx<'a>, rows: Rc<dyn ItemModel>, proxy: bool) -> Self {
        Self {
            engine: cx.engine,
            me: cx.this,
            rows,
            proxy,
        }
    }

    fn len(&self) -> i32 {
        i32::try_from(self.rows.row_count()).unwrap_or(i32::MAX)
    }

    /// What `v` names, saying so when a proxy is given another's index.
    fn at(&self, v: &Value) -> Result<At, EngineError> {
        Ok(match read_index(self.engine, v)? {
            None => At::Top,
            Some(i) if self.proxy && i.model != Some(self.me) => {
                self.engine.warn(
                    "QSortFilterProxyModel: index from wrong model passed to mapToSource"
                        .to_owned(),
                );
                At::Wrong
            }
            Some(i) => At::Row(i.row),
        })
    }

    /// [`Items::at`] for a parent, which may be left out.
    fn parent_at(&self, v: &Value) -> Result<At, EngineError> {
        match v {
            Value::Undefined => Ok(At::Top),
            v => self.at(v),
        }
    }

    /// The row `at` names when the model has it: an index outlives its row.
    fn row(&self, at: At) -> Option<usize> {
        match at {
            At::Row(r) if (0..self.len()).contains(&r) => usize::try_from(r).ok(),
            _ => None,
        }
    }

    fn index_at(&self, row: i32, column: i32) -> Value {
        if (0..self.len()).contains(&row) && column == 0 {
            make_index(self.engine, Some(self.me), &[(row, 0)])
        } else {
            invalid_index(self.engine)
        }
    }

    pub(crate) fn index(
        &self,
        row: &Value,
        column: &Value,
        parent: &Value,
    ) -> Result<Value, EngineError> {
        if matches!((row, column), (Value::Undefined, _) | (_, Value::Undefined)) {
            return Err(no_overload(&[
                "index(int,int)",
                "index(int,int,QModelIndex)",
            ]));
        }
        Ok(match self.parent_at(parent)? {
            At::Row(_) => invalid_index(self.engine),
            At::Top | At::Wrong => self.index_at(int(row), int(column)),
        })
    }

    pub(crate) fn has_index(
        &self,
        row: &Value,
        column: &Value,
        parent: &Value,
    ) -> Result<bool, EngineError> {
        if matches!((row, column), (Value::Undefined, _) | (_, Value::Undefined)) {
            return Err(no_overload(&[
                "hasIndex(int,int)",
                "hasIndex(int,int,QModelIndex)",
            ]));
        }
        Ok(self.parent_at(parent)? == At::Top
            && (0..self.len()).contains(&int(row))
            && int(column) == 0)
    }

    /// The items of a list have no parent.
    pub(crate) fn parent(&self, index: &Value) -> Result<Value, EngineError> {
        if matches!(index, Value::Undefined) {
            return Err(needed());
        }
        read_index(self.engine, index)?;
        Ok(invalid_index(self.engine))
    }

    pub(crate) fn sibling(
        &self,
        row: &Value,
        column: &Value,
        index: &Value,
    ) -> Result<Value, EngineError> {
        if [row, column, index]
            .iter()
            .any(|v| matches!(v, Value::Undefined))
        {
            return Err(needed());
        }
        read_index(self.engine, index)?;
        Ok(self.index_at(int(row), int(column)))
    }

    pub(crate) fn row_count(&self, parent: &Value) -> Result<i32, EngineError> {
        Ok(match self.parent_at(parent)? {
            At::Top => self.len(),
            At::Row(_) | At::Wrong => 0,
        })
    }

    pub(crate) fn column_count(&self, parent: &Value) -> Result<i32, EngineError> {
        Ok(i32::from(self.parent_at(parent)? == At::Top))
    }

    pub(crate) fn has_children(&self, parent: &Value) -> Result<bool, EngineError> {
        Ok(self.row_count(parent)? > 0)
    }

    pub(crate) fn flags(&self, index: &Value) -> Result<i32, EngineError> {
        if matches!(index, Value::Undefined) {
            return Err(needed());
        }
        Ok(match self.at(index)? {
            At::Row(_) => {
                let mine =
                    read_index(self.engine, index)?.is_some_and(|i| i.model == Some(self.me));
                NO_CHILDREN | if mine { ITEM_FLAGS } else { 0 }
            }
            At::Top | At::Wrong => 0,
        })
    }

    /// The name of the role `role` names; `None` for a number no role has.
    fn role(&self, role: &Value) -> Option<Atom> {
        let names = self.rows.role_names();
        let number = role.to_number();
        if let Value::String(name) = role {
            if names.contains(name) {
                return Some(name.clone());
            }
            // A name that is no role's. Rows that are values may know it.
            if number.is_nan() {
                return names.is_empty().then(|| name.clone());
            }
        }
        // `undefined` and `null` are 0, the first.
        let number = usize::try_from(number as i32).ok()?;
        if names.is_empty() {
            // Rows that are values have one role, themselves.
            return (number == 0).then(|| Atom::intern("modelData"));
        }
        names.get(number).cloned()
    }

    pub(crate) fn data(&self, index: &Value, role: &Value) -> Result<Value, EngineError> {
        if matches!(index, Value::Undefined) {
            return Err(no_overload(&["data(QModelIndex)", "data(QModelIndex,int)"]));
        }
        let row = self.row(self.at(index)?);
        Ok(match (row, self.role(role)) {
            (Some(row), Some(role)) => self.engine.row_role(&*self.rows, row, &role),
            _ => Value::Undefined,
        })
    }

    pub(crate) fn set_data(
        &self,
        index: &Value,
        value: &Value,
        role: &Value,
    ) -> Result<bool, EngineError> {
        if matches!(index, Value::Undefined) {
            return Err(no_overload(&[
                "setData(QModelIndex,QVariant)",
                "setData(QModelIndex,QVariant,int)",
            ]));
        }
        let row = self.row(self.at(index)?);
        Ok(match (row, self.role(role)) {
            (Some(row), Some(role)) => self.rows.set_converted(self.engine, row, &role, value),
            _ => false,
        })
    }

    /// The indexes of the rows from `start` on whose `role` is `value`,
    /// the way `flags` says; the first one, or as many as `hits`.
    pub(crate) fn find(
        &self,
        start: &Value,
        role: &Value,
        value: &Value,
        hits: &Value,
        flags: &Value,
    ) -> Result<Value, EngineError> {
        if [start, role, value]
            .iter()
            .any(|v| matches!(v, Value::Undefined))
        {
            return Err(no_overload(&[
                "match(QModelIndex,int,QVariant)",
                "match(QModelIndex,int,QVariant,int)",
                "match(QModelIndex,int,QVariant,int,Qt::MatchFlags)",
            ]));
        }
        let start = read_index(self.engine, start)?;
        let hits = match hits {
            Value::Undefined => 1,
            v => int(v),
        };
        let flags = match flags {
            Value::Undefined => flag::STARTS_WITH | flag::WRAP,
            v => int(v),
        };
        let none = Ok(Value::list(Vec::new()));
        let (Some(start), Some(role)) = (start, self.role(role)) else {
            return none;
        };
        let most = match hits {
            -1 => usize::MAX,
            n => usize::try_from(n).unwrap_or(0),
        };
        let exactly = flags & flag::HOW == 0;
        let text = if exactly {
            None
        } else {
            match TextMatch::new(self.engine, flags, value, false) {
                Ok(t) => Some(t),
                Err(why) => {
                    self.warn(&alloc::format!(
                        "match: \"{}\" is no pattern: {why}",
                        self.engine.to_js_string(value)
                    ));
                    return none;
                }
            }
        };
        let count = self.rows.row_count();
        let first = usize::try_from(start.row).unwrap_or(0).min(count);
        let wrapped = if flags & flag::WRAP != 0 { first } else { 0 };
        let found = (first..count)
            .chain(0..wrapped)
            .filter(|row| {
                let has = self.engine.row_role(&*self.rows, *row, &role);
                match &text {
                    Some(t) => t.fits(self.engine, self.engine.value_text(&has).as_str()),
                    None => equal(self.engine, &has, value),
                }
            })
            .take(most)
            .map(|row| self.index_at(row as i32, 0))
            .collect();
        Ok(Value::list(found))
    }

    fn warn(&self, what: &str) {
        let at = self.engine.declared_at(self.me).unwrap_or_default();
        let builtin = if self.proxy {
            "SortFilterProxyModel"
        } else {
            "ListModel"
        };
        let ty = self.engine.warning_type_name(self.me, builtin);
        self.engine.warn(alloc::format!("{at}QML {ty}: {what}"));
    }
}

/// The row `index` names, for a proxy's `function` that maps the indexes of
/// `model`; `None` for the invalid index and, said as Qt says it, for
/// another model's.
pub(crate) fn row_to_map(
    engine: &Engine,
    index: &Value,
    model: Option<ObjectId>,
    function: &str,
) -> Result<Option<usize>, EngineError> {
    if matches!(index, Value::Undefined) {
        return Err(needed());
    }
    let Some(named) = read_index(engine, index)? else {
        return Ok(None);
    };
    if named.model != model {
        engine.warn(alloc::format!(
            "QSortFilterProxyModel: index from wrong model passed to {function}"
        ));
        return Ok(None);
    }
    Ok(usize::try_from(named.row).ok())
}

/// Whether a cell has the value looked for, as `Qt.MatchExactly` compares:
/// a text is a number or a bool that reads as it, and what has no text is
/// nothing's equal.
fn equal(engine: &Engine, has: &Value, wanted: &Value) -> bool {
    match (has, wanted) {
        (Value::String(a), Value::String(b)) => a == b,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::String(t), Value::Bool(b)) | (Value::Bool(b), Value::String(t)) => {
            matches!(
                (t.as_str(), b),
                ("true" | "1", true) | ("false" | "0", false)
            )
        }
        (Value::Bool(b), n) | (n, Value::Bool(b)) => n.as_number() == Some(f64::from(u8::from(*b))),
        (Value::String(t), n) | (n, Value::String(t)) => match n {
            Value::Int(_) | Value::Enum(_) => t
                .trim()
                .parse::<i64>()
                .is_ok_and(|t| Some(t as f64) == n.as_number()),
            Value::Real(n) => t.trim().parse::<f64>().is_ok_and(|t| t == *n),
            Value::Url(_) | Value::Color(_) => *t == n.to_js_string(),
            _ => false,
        },
        (Value::Undefined | Value::Null, _) | (_, Value::Undefined | Value::Null) => false,
        (a, b) => match (engine.js_date(a), engine.js_date(b)) {
            (Some(a), Some(b)) => a == b,
            _ => a.strict_equals(b),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_is_equal_to_what_reads_as_it() {
        let e = Engine::new();
        let text = |t: &str| Value::String(t.into());
        // Qt 6.11.2, a ListModel's `match` with `Qt.MatchExactly`.
        let cases = [
            (Value::Real(3.0), Value::Int(3), true),
            (Value::Real(3.0), text("3.0"), true),
            (Value::Real(3.0), text(" 3"), true),
            (Value::Real(3.0), text("x"), false),
            (Value::Real(0.0), text(""), false),
            (Value::Real(1.0), Value::Bool(true), true),
            (Value::Real(1.0), text("true"), false),
            (text("3"), Value::Int(3), true),
            (text("3.0"), Value::Int(3), false),
            (text("3.5"), Value::Real(3.5), true),
            (text("true"), Value::Bool(true), true),
            (text("1"), Value::Bool(true), true),
            (text("0"), Value::Bool(false), true),
            (text(""), Value::Bool(false), false),
            (Value::Bool(true), text("x"), false),
            (Value::Bool(true), Value::Int(5), false),
            (Value::Bool(false), Value::Int(0), true),
            (text("a"), text("A"), false),
            (text(""), Value::Null, false),
            (Value::Null, Value::Null, false),
        ];
        for (has, wanted, is) in cases {
            assert_eq!(equal(&e, &has, &wanted), is, "{has:?} and {wanted:?}");
        }
    }
}
