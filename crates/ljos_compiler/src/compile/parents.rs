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
/// through `parent`. Only an object that is an Item, and does not bind its
/// own `parent`, is one.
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
        && is_item(index, tree, types)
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

fn is_item<O: TypeOracle>(index: usize, tree: &Tree<'_, O::Type>, types: &Types<'_, O>) -> bool {
    let oracle = types.oracle;
    let (Some(kind), Some(item)) = (
        tree.objects[index].kind.as_ref(),
        oracle.module_type("QtQuick", "Item"),
    ) else {
        return false;
    };
    let mut at = types.base(kind);
    for _ in 0..64 {
        let Some(here) = at else {
            return false;
        };
        if here == item {
            return true;
        }
        at = oracle.prototype(here);
    }
    false
}

fn binds_parent(object: &LjosObject<'_>) -> bool {
    object.members.iter().any(|member| {
        matches!(member, LjosMember::Binding(binding) if binding.name.as_simple() == Some("parent"))
    })
}
