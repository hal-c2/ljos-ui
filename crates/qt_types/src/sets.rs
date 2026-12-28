//! The two sets of types Ljós has: the whole one a desktop program chooses
//! from, and the small one of `ljos_bare_ui`, which a program for a device
//! has in its place (see "The small set" in the crate's documentation).
//!
//! Both are read from Ljós's own descriptions, whatever Qt's table says: a
//! tool that tells what a program for a size tier may use asks what Ljós
//! has, not what Qt has. Each is a table of its own. Types of the two have
//! the same names and not the same members, so an answer of one is never
//! mixed with one of the other: a [`Type`] here is asked here.

use std::sync::OnceLock;

use crate::{OWN, Table, read};

/// The small set's description of its types, as committed, in the format of
/// `ljos.txt`: kept so by `crates/ljos_cli/tests/it/device_types.rs`.
const SMALL: &str = include_str!("ljos_device.txt");

/// One of the two sets of types.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Set {
    /// What `ljos_bare_ui` registers.
    Small,
    /// What the toolkit registers.
    Whole,
}

/// A type as one of the sets has it.
#[derive(Clone, Copy, Debug)]
pub struct Type {
    set: Set,
    ty: &'static crate::Type,
}

impl Set {
    fn table(self) -> &'static Table {
        static SMALL_TABLE: OnceLock<Table> = OnceLock::new();
        static WHOLE_TABLE: OnceLock<Table> = OnceLock::new();
        match self {
            Set::Small => SMALL_TABLE.get_or_init(|| read("", SMALL)),
            Set::Whole => WHOLE_TABLE.get_or_init(|| read("", OWN)),
        }
    }

    /// Whether the set has anything in the module `uri`.
    pub fn has_module(self, uri: &str) -> bool {
        self.table().modules.contains_key(uri)
    }

    /// The type `name` of the module `uri`, or of one that comes with it.
    pub fn type_named(self, uri: &str, name: &str) -> Option<Type> {
        let table = self.table();
        let index = table.type_named(uri, name, &mut Vec::new())?;
        Some(Type {
            set: self,
            ty: &table.types[index],
        })
    }

    /// What this set has by the name of `of`, a type of the other one.
    pub fn same_as(self, of: Type) -> Option<Type> {
        let (module, name) = of.ty.class.rsplit_once('.')?;
        self.type_named(module, name)
    }
}

impl Type {
    /// Whether it is `QtObject`, which says of an object only that it is
    /// one.
    pub fn is_any_object(self) -> bool {
        self.ty.name == "QtObject"
    }

    /// Whether the type is `of`, a type of the same set, or is made on it.
    pub fn inherits(self, of: Type) -> bool {
        self.set == of.set
            && self
                .ty
                .find_in(self.set.table(), false, &|ty| {
                    (ty.class == of.ty.class).then_some(())
                })
                .is_some()
    }

    /// The property that takes the objects written inside one of the type.
    pub fn default_property(self) -> Option<&'static str> {
        self.ty
            .find_in(self.set.table(), false, &|ty| ty.default_property)
    }

    pub fn has_property(self, name: &str) -> bool {
        self.ty.property_in(self.set.table(), name).is_some()
    }

    /// The type of what the property `name` holds, for what is under it
    /// (`font.bold`). A list has none: what is under it is the list's own,
    /// not its elements'.
    pub fn value_type(self, name: &str) -> Option<Type> {
        let table = self.set.table();
        let property = self.ty.property_in(table, name)?;
        if property.is_list {
            return None;
        }
        let index = table.classes.get(property.type_name)?;
        Some(Type {
            set: self.set,
            ty: &table.types[*index],
        })
    }

    /// Whether the type has the signal `name`: a property's change signal
    /// is one, listed or not.
    pub fn has_signal(self, name: &str) -> bool {
        let listed = self.ty.find_in(self.set.table(), false, &|ty| {
            ty.signals
                .iter()
                .any(|signal| signal.name == name)
                .then_some(())
        });
        listed.is_some()
            || name
                .strip_suffix("Changed")
                .is_some_and(|property| self.has_property(property))
    }

    pub fn has_method(self, name: &str) -> bool {
        self.ty
            .find_in(self.set.table(), false, &|ty| {
                ty.methods.contains(&name).then_some(())
            })
            .is_some()
    }

    /// What `Name.` is on another object, for a type that attaches.
    pub fn attached(self) -> Option<Type> {
        Some(Type {
            set: self.set,
            ty: self.ty.attached_in(self.set.table())?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Set;

    /// The tables' own files hold this in full, defaults and types too
    /// (`device_types.rs`): here only that both are read, and as two.
    #[test]
    fn the_two_sets_are_read_apart() {
        for set in [Set::Small, Set::Whole] {
            let item = set.type_named("QtQuick", "Item").expect("both have Item");
            assert!(item.has_property("width"), "{set:?}");
            assert!(item.has_signal("widthChanged"), "{set:?}");
            assert!(!item.has_property("nowhere"), "{set:?}");
            assert!(!item.has_signal("nowhereChanged"), "{set:?}");
            let text = set.type_named("QtQuick", "Text").expect("both have Text");
            let font = text.value_type("font").expect("a font has members");
            assert!(font.has_property("pixelSize"), "{set:?}");
            assert!(text.inherits(item) && !item.inherits(text), "{set:?}");
            let object = set.type_named("QtQml", "QtObject").expect("both have it");
            assert!(item.inherits(object) && !font.inherits(object), "{set:?}");
            assert_eq!(item.default_property(), Some("data"), "{set:?}");
            let keys = set.type_named("QtQuick", "Keys").expect("both have Keys");
            assert!(
                keys.attached()
                    .is_some_and(|keys| keys.has_signal("pressed"))
            );
            assert!(item.has_property("children"), "{set:?}");
            assert!(item.value_type("children").is_none(), "{set:?}");
        }
        let parent = Set::Whole
            .type_named("QtQuick", "Item")
            .and_then(|item| item.value_type("parent"))
            .expect("the parent is an Item");
        assert!(!parent.is_any_object());
        assert!(
            Set::Small
                .same_as(parent)
                .is_some_and(|item| item.has_property("horizontalCenter"))
        );
        assert!(Set::Whole.type_named("QtQuick", "ListView").is_some());
        assert!(Set::Small.type_named("QtQuick", "ListView").is_none());
        assert!(Set::Whole.has_module("QtQuick.Controls"));
        assert!(!Set::Small.has_module("QtQuick.Controls"));
    }
}
