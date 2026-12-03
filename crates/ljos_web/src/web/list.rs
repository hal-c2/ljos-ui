//! `#[ljos(list)]` on the web: the field holds the objects, the face shows
//! them as an array of faces, and the engine's list calls edit the field by
//! the property's number as they do natively.

use std::rc::Rc;

use js_sys::{Array, Reflect};
use wasm_bindgen::JsValue;

use super::store::{
    ConvertError, Cx, Engine, EngineError, ObjectId, PropIndex, edit_list, face_of, id_of,
    list_hooks, read_list,
};
use super::value::LjosValue;

/// The field type of a list property: the objects, in order.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct LjosList(Rc<Vec<ObjectId>>);

impl LjosList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn iter(&self) -> impl Iterator<Item = ObjectId> + '_ {
        self.0.iter().copied()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The objects, copied out.
    pub fn objects(&self) -> Vec<ObjectId> {
        self.0.to_vec()
    }

    pub(super) fn edit(&mut self) -> &mut Vec<ObjectId> {
        Rc::make_mut(&mut self.0)
    }
}

impl From<Vec<ObjectId>> for LjosList {
    fn from(objects: Vec<ObjectId>) -> Self {
        Self(Rc::new(objects))
    }
}

impl FromIterator<ObjectId> for LjosList {
    fn from_iter<I: IntoIterator<Item = ObjectId>>(objects: I) -> Self {
        Self(Rc::new(objects.into_iter().collect()))
    }
}

impl std::fmt::Debug for LjosList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl LjosValue for LjosList {
    type Wire = JsValue;
    /// An array of objects; what is not an object is dropped, as natively a
    /// list of objects keeps only the objects.
    fn from_js(value: &JsValue) -> Result<Self, ConvertError> {
        if value.is_null() || value.is_undefined() {
            return Ok(Self::new());
        }
        if !Array::is_array(value) {
            return Err(ConvertError::new("list"));
        }
        Ok(Array::from(value)
            .iter()
            .filter_map(|v| id_of(&v))
            .collect())
    }
    fn to_js(&self) -> JsValue {
        self.iter().filter_map(face_of).collect::<Array>().into()
    }
    fn into_wire(self) -> JsValue {
        self.to_js()
    }
    fn from_wire(wire: JsValue) -> Result<Self, ConvertError> {
        Self::from_js(&wire)
    }
    fn same(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

/// Takes an append to a list property; `cx.this` is the list's object, as
/// natively.
pub type ListAppend = fn(&Cx<'_>, ObjectId) -> Result<(), EngineError>;
/// Puts an item right before another (`anchor`) in a list property.
pub type ListInsert = fn(&Cx<'_>, ObjectId, ObjectId) -> Result<(), EngineError>;
/// Takes an item out of a list property.
pub type ListRemove = fn(&Cx<'_>, ObjectId) -> Result<(), EngineError>;

/// A list property's hooks, as `#[ljos(append, insert, remove)]` names them.
#[derive(Clone, Copy, Debug, Default)]
pub struct ListHooks {
    pub append: Option<ListAppend>,
    pub insert: Option<ListInsert>,
    pub remove: Option<ListRemove>,
}

impl Engine {
    /// Appends `item` to the list property `prop` of `obj`, through the
    /// property's append hook if it has one.
    pub fn list_append(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        item: ObjectId,
    ) -> Result<(), EngineError> {
        match list_hooks(obj, prop)?.append {
            Some(hook) => hook(&Cx::new(self, obj), item),
            None => self.list_push(obj, prop, item),
        }
    }

    /// Inserts `item` before `anchor`, through the insert hook if there is
    /// one; false when `anchor` is not in the list.
    pub fn list_insert(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        item: ObjectId,
        anchor: ObjectId,
    ) -> Result<bool, EngineError> {
        if !read_list(obj, prop)?.iter().any(|o| o == anchor) {
            return Ok(false);
        }
        match list_hooks(obj, prop)?.insert {
            Some(hook) => hook(&Cx::new(self, obj), item, anchor).map(|()| true),
            None => self.list_insert_before(obj, prop, item, anchor),
        }
    }

    /// Appends with no hook: what a hook stores the item with.
    pub fn list_push(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        item: ObjectId,
    ) -> Result<(), EngineError> {
        edit_list(obj, prop, |items| {
            items.push(item);
            true
        })
        .map(drop)
    }

    pub fn list_insert_before(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        item: ObjectId,
        anchor: ObjectId,
    ) -> Result<bool, EngineError> {
        edit_list(obj, prop, |items| {
            match items.iter().position(|o| *o == anchor) {
                Some(at) => {
                    items.insert(at, item);
                    true
                }
                None => false,
            }
        })
    }

    /// Takes `item` out, through the remove hook if there is one; false when
    /// it was not in the list.
    pub fn list_remove(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        item: ObjectId,
    ) -> Result<bool, EngineError> {
        if !read_list(obj, prop)?.iter().any(|o| o == item) {
            return Ok(false);
        }
        if let Some(hook) = list_hooks(obj, prop)?.remove {
            return hook(&Cx::new(self, obj), item).map(|()| true);
        }
        edit_list(obj, prop, |items| {
            match items.iter().position(|o| *o == item) {
                Some(at) => {
                    items.remove(at);
                    true
                }
                None => false,
            }
        })
    }

    pub fn list_truncate(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        len: usize,
    ) -> Result<(), EngineError> {
        edit_list(obj, prop, |items| {
            let longer = items.len() > len;
            items.truncate(len);
            longer
        })
        .map(drop)
    }

    pub fn list_clear(&self, obj: ObjectId, prop: PropIndex) -> Result<(), EngineError> {
        self.list_truncate(obj, prop, 0)
    }

    pub fn list_count(&self, obj: ObjectId, prop: PropIndex) -> usize {
        read_list(obj, prop).map_or(0, |l| l.len())
    }

    pub fn list_at(&self, obj: ObjectId, prop: PropIndex, i: usize) -> Option<ObjectId> {
        read_list(obj, prop).ok()?.iter().nth(i)
    }

    /// The objects declared inside `obj`: an item's `data` (its resources,
    /// then its visual children), or what another object's face lists as
    /// `resources`. Tracked, as the face's lists are.
    pub fn children(&self, obj: ObjectId) -> Vec<ObjectId> {
        let Some(face) = face_of(obj) else {
            return Vec::new();
        };
        ["data", "resources"]
            .into_iter()
            .map(|name| Reflect::get(&face, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED))
            .find(Array::is_array)
            .and_then(|list| LjosList::from_js(&list).ok())
            .map(|list| list.objects())
            .unwrap_or_default()
    }
}
