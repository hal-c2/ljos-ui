//! The item an object of a file has for its `parent` when it is made, where
//! the file says which: the item it is written in, when that one keeps its
//! children (features/language/item-parent.feature).

use std::collections::HashMap;

use ljos_front::{
    TypeOracle,
    scope::{Tree, is_group},
    types::Types,
};
use ljos_syntax::ast::{LjosBindingValue, LjosMember, LjosObject};

/// The objects of the file written straight inside an item whose children
/// are its own, by index of the tree, with the index of that item.
///
/// An Item's `parent` is an Item. One written in a Column has the Column
/// for its parent when it is made, so what the Column declares is read
/// through `parent`. The same holds of a Timer, a pointer handler or a
/// Popup, which is no Item but has a `parent` all the same. An object that
/// binds its own `parent`, or whose component does, is not one.
///
/// Qt 6.11: in a Column each of them has the Column for its `parent`.
///
/// DECISION: a script may still move it (`note.parent = root`); what is read
/// is the item the file puts it in, as a binding of the size reads it.
pub(crate) fn kept_children<O: TypeOracle>(
    root: &LjosObject<'_>,
    tree: &Tree<'_, O::Type>,
    types: &Types<'_, O>,
) -> HashMap<usize, usize> {
    let mut kept = HashMap::new();
    walk(root, None, tree, types, &mut kept);
    kept
}

fn walk<O: TypeOracle>(
    object: &LjosObject<'_>,
    parent: Option<usize>,
    tree: &Tree<'_, O::Type>,
    types: &Types<'_, O>,
    kept: &mut HashMap<usize, usize>,
) {
    let index = if is_group(object) {
        None
    } else {
        tree.index_of(object)
    };
    if let (Some(parent), Some(index)) = (parent, index)
        && is_given_parent(index, tree, types)
        && !binds_parent(object)
        && tree.objects[parent]
            .kind
            .as_ref()
            .is_some_and(|kind| types.keeps_children(kind))
    {
        kept.insert(index, parent);
    }
    for member in &object.members {
        match member {
            LjosMember::Object(child) => walk(child, index, tree, types, kept),
            LjosMember::Binding(binding) => value(&binding.value, tree, types, kept),
            LjosMember::Property(declaration) => {
                if let Some(given) = &declaration.value {
                    value(given, tree, types, kept);
                }
            }
            LjosMember::InlineComponent(inline) => walk(&inline.object, None, tree, types, kept),
            LjosMember::Signal(_) | LjosMember::Function(_) | LjosMember::Enum(_) => {}
        }
    }
}

/// An object given as a property's value is put where the property says,
/// not in the object it is written in; what is inside it is walked.
fn value<O: TypeOracle>(
    given: &LjosBindingValue<'_>,
    tree: &Tree<'_, O::Type>,
    types: &Types<'_, O>,
    kept: &mut HashMap<usize, usize>,
) {
    match given {
        LjosBindingValue::Object(object) => walk(object, None, tree, types, kept),
        LjosBindingValue::Objects(objects) => {
            for object in objects {
                walk(object, None, tree, types, kept);
            }
        }
        LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => {}
    }
}

/// Whether the item an object is put in is what the object's `parent` says:
/// the property is its type's, not one a component declares over it nor one
/// it binds, and holds an Item. The type of the property may be a base of
/// Item's, as the table has it for a Timer; an Object3D's holds an Object3D.
fn is_given_parent<O: TypeOracle>(
    index: usize,
    tree: &Tree<'_, O::Type>,
    types: &Types<'_, O>,
) -> bool {
    let oracle = types.oracle;
    let Some(kind) = tree.objects[index].kind.as_ref() else {
        return false;
    };
    let base = types.base(kind);
    // Qt 6.11: a ParentChange's `parent` is where it puts its target, and is
    // null until it is written, whatever item the change is in.
    let change = oracle.module_type("QtQuick", "ParentChange");
    if change.is_some_and(|change| ancestry(oracle, base).any(|ty| ty == change)) {
        return false;
    }
    let Some(held) = base
        .and_then(|base| oracle.property(base, "parent"))
        .and_then(|parent| parent.value)
    else {
        return false;
    };
    ancestry(oracle, oracle.module_type("QtQuick", "Item")).any(|ty| ty == held)
        && !types.bound_by_components(kind).contains("parent")
        && !types.component_properties(kind).contains(&"parent")
}

/// `ty` and what it inherits, the nearest first; bounded, as a table may name
/// a type its own ancestor.
fn ancestry<O: TypeOracle>(oracle: &O, ty: Option<O::Type>) -> impl Iterator<Item = O::Type> {
    std::iter::successors(ty, |ty| oracle.prototype(*ty)).take(64)
}

fn binds_parent(object: &LjosObject<'_>) -> bool {
    object.members.iter().any(|member| {
        matches!(member, LjosMember::Binding(binding) if binding.name.as_simple() == Some("parent"))
    })
}
