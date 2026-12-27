//! What the engine says of itself that the registry's dump does not carry,
//! for whoever writes a table of types from a running engine (the front end
//! reads QML against such a table, and cannot link the engine to ask).
//!
//! The registry knows the types and their members. A table also needs the
//! value types and what is under them (`font.bold`), the enums of the `Qt`
//! namespace, which module comes with which, which types are one object or
//! a QML file, and which take more in their body than their own members.
//! Each is said here by the code that implements it, so that none has to be
//! kept in a list beside the table.

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::engine::Engine;
use crate::meta::MetaObject;
use crate::types::TypeTag;
use crate::value_custom::{self, CustomValue};

/// A value type, by the name QML has for it.
#[derive(Clone, Copy, Debug)]
pub struct ValueType {
    pub tag: fn() -> TypeTag,
    /// The module that has the type, as Qt documents the value types
    /// (doc.qt.io/qt-6/qmlvaluetypes.html): the language's own and the
    /// geometry ones come with `QtQml`, the visual ones with `QtQuick`.
    pub module: &'static str,
    /// The members that can be written one at a time (`font.bold: true`),
    /// each with the name of its type. What [`crate::Value::with_member`]
    /// takes. An enum is named by the type that has it, as a property's is
    /// (`Font.Capitalization`).
    pub members: &'static [(&'static str, &'static str)],
    /// The members a script reads and nothing writes (`rect.left`), each
    /// with the name of its type.
    pub readonly: &'static [(&'static str, &'static str)],
}

const fn plain(tag: fn() -> TypeTag, module: &'static str) -> ValueType {
    ValueType {
        tag,
        module,
        members: &[],
        readonly: &[],
    }
}

const QML: &str = "QtQml";
const QUICK: &str = "QtQuick";

/// Every value type the engine has. A property declared with one holds a
/// copy, not a reference.
pub const VALUE_TYPES: &[ValueType] = &[
    plain(|| TypeTag::Var, QML),
    plain(|| TypeTag::Bool, QML),
    plain(|| TypeTag::Int, QML),
    plain(|| TypeTag::Real, QML),
    plain(|| TypeTag::String, QML),
    plain(|| TypeTag::Url, QML),
    ValueType {
        tag: || TypeTag::Color,
        module: QUICK,
        members: &[
            ("r", "real"),
            ("g", "real"),
            ("b", "real"),
            ("a", "real"),
            ("hsvHue", "real"),
            ("hsvSaturation", "real"),
            ("hsvValue", "real"),
            ("hslHue", "real"),
            ("hslSaturation", "real"),
            ("hslLightness", "real"),
        ],
        readonly: &[("valid", "bool")],
    },
    ValueType {
        tag: || TypeTag::Font,
        module: QUICK,
        members: &[
            ("family", "string"),
            ("families", "var"),
            ("pointSize", "real"),
            ("pixelSize", "int"),
            // Ljós's name for it (docs/DIALECT.md §4.13).
            ("size", "int"),
            ("weight", "int"),
            ("bold", "bool"),
            ("italic", "bool"),
            ("underline", "bool"),
            ("strikeout", "bool"),
            ("letterSpacing", "real"),
            ("wordSpacing", "real"),
            ("capitalization", "Font.Capitalization"),
            ("hintingPreference", "Font.HintingPreference"),
            ("scaleWithSystem", "bool"),
            ("styleName", "string"),
            ("overline", "bool"),
            ("kerning", "bool"),
            ("preferShaping", "bool"),
            ("contextFontMerging", "bool"),
            ("preferTypoLineMetrics", "bool"),
            ("features", "var"),
            ("variableAxes", "var"),
        ],
        readonly: &[],
    },
    ValueType {
        tag: || TypeTag::Point,
        module: QML,
        members: &[("x", "real"), ("y", "real")],
        readonly: &[],
    },
    ValueType {
        tag: || TypeTag::Size,
        module: QML,
        members: &[("width", "real"), ("height", "real")],
        readonly: &[],
    },
    ValueType {
        tag: || TypeTag::Rect,
        module: QML,
        members: &[
            ("x", "real"),
            ("y", "real"),
            ("width", "real"),
            ("height", "real"),
        ],
        readonly: &[
            ("left", "real"),
            ("right", "real"),
            ("top", "real"),
            ("bottom", "real"),
        ],
    },
    ValueType {
        tag: || TypeTag::Vector2d,
        module: QUICK,
        members: &[("x", "real"), ("y", "real")],
        readonly: &[],
    },
    ValueType {
        tag: || TypeTag::Vector3d,
        module: QUICK,
        members: &[("x", "real"), ("y", "real"), ("z", "real")],
        readonly: &[],
    },
    ValueType {
        tag: || TypeTag::Vector4d,
        module: QUICK,
        members: &[("x", "real"), ("y", "real"), ("z", "real"), ("w", "real")],
        readonly: &[],
    },
    ValueType {
        tag: || TypeTag::Quaternion,
        module: QUICK,
        members: &[
            ("scalar", "real"),
            ("x", "real"),
            ("y", "real"),
            ("z", "real"),
        ],
        readonly: &[],
    },
];

fn built_in(ty: &TypeTag) -> Option<&'static ValueType> {
    VALUE_TYPES.iter().find(|value| (value.tag)() == *ty)
}

/// The members of the built-in value type `ty` ([`ValueType::members`]),
/// each with the name of its type; none for another type.
pub(crate) fn members_of(ty: &TypeTag) -> &'static [(&'static str, &'static str)] {
    built_in(ty).map_or(&[], |value| value.members)
}

/// The name of the type of the member `name` of the built-in value type
/// `ty`, one a file can give it ([`ValueType::members`]).
pub(crate) fn member_named(ty: &TypeTag, name: &str) -> Option<&'static str> {
    let mut members = members_of(ty).iter();
    members.find_map(|(member, of)| (*member == name).then_some(*of))
}

/// The type of the member `name` of the value type `ty`; `None` where it has
/// none, and for one of a type that is no [`TypeTag`]: an enum of the font,
/// or one the table calls `var`.
pub(crate) fn member_type(ty: &TypeTag, name: &str) -> Option<TypeTag> {
    if matches!(ty, TypeTag::Custom(_)) {
        return value_custom::member_type(ty, name);
    }
    let of = member_named(ty, name)?;
    (of != "var" && !of.starts_with("Font.")).then(|| TypeTag::parse(of))
}

/// A value type as a table describes it: one of [`VALUE_TYPES`], or one a
/// module brings ([`Engine::described_values`]).
#[derive(Clone, Debug)]
pub struct DescribedValue {
    pub module: String,
    pub name: String,
    pub members: Vec<DescribedMember>,
    /// What a script may call on a value, for a type of a module.
    pub methods: Vec<&'static str>,
}

/// A member of a [`DescribedValue`], with the name of its type.
#[derive(Clone, Copy, Debug)]
pub struct DescribedMember {
    pub name: &'static str,
    pub ty: &'static str,
    /// Nothing writes it: not a file, not a script.
    pub is_readonly: bool,
}

impl TypeTag {
    /// The module a file imports for this type, when it is a value type
    /// with members of its own.
    pub fn members_module(&self) -> Option<&'static str> {
        if let TypeTag::Custom(name) = self {
            return Some(value_custom::find(name)?.module());
        }
        let value = built_in(self)?;
        (!value.members.is_empty()).then_some(value.module)
    }
}

/// One enum of the `Qt` namespace (`Qt.AlignLeft`).
#[derive(Clone, Debug)]
pub struct QtNamespaceEnum {
    /// What a property is declared with: `Alignment`. Empty for the keys
    /// the engine has without the name of their enum.
    pub name: &'static str,
    /// For flags, the name of one key's enum (`AlignmentFlag`); else empty.
    pub alias: &'static str,
    pub keys: Vec<(&'static str, i64)>,
}

/// The enums a script reads off `Qt`, which is not a registered type: the
/// engine gives every script that object.
pub fn qt_namespace() -> Vec<QtNamespaceEnum> {
    let mut enums: Vec<QtNamespaceEnum> = crate::qt_enums::QT_ENUMS
        .iter()
        .map(|e| QtNamespaceEnum {
            name: e.name,
            alias: e.alias,
            keys: e.keys.to_vec(),
        })
        .collect();
    let named = |key: &str| enums.iter().any(|e| e.keys.iter().any(|(k, _)| *k == key));
    let rest: Vec<(&'static str, i64)> = crate::js::QT_ENUM_KEYS
        .iter()
        .chain(crate::qt_keys::QT_KEY_ENUMS)
        .filter(|(key, _)| !named(key))
        .copied()
        .collect();
    if !rest.is_empty() {
        enums.push(QtNamespaceEnum {
            name: "",
            alias: "",
            keys: rest,
        });
    }
    enums
}

/// The modules that come with a module.
#[derive(Default)]
struct Imports(RefCell<Vec<(String, String)>>);

/// The types whose body is not only members of theirs.
#[derive(Default)]
struct OpenBodies(RefCell<Vec<&'static MetaObject>>);

impl Engine {
    /// Says that what is written in an object of this type is not only
    /// members of the type: a `Connections` has handlers for the signals of
    /// another object, a `ListElement` the roles of its row. Whatever reads
    /// QML before the engine does then holds no name in such a body to be
    /// a mistake.
    pub fn register_open_body(&self, meta: &'static MetaObject) {
        let bodies = self.extension::<OpenBodies>();
        let mut bodies = bodies.0.borrow_mut();
        if !bodies.iter().any(|known| core::ptr::eq(*known, meta)) {
            bodies.push(meta);
        }
    }

    /// Whether the type itself was registered with
    /// [`Engine::register_open_body`]. What derives from it is as open, and
    /// is not asked about here.
    pub fn has_open_body(&self, meta: &MetaObject) -> bool {
        let bodies = self.extension::<OpenBodies>();
        bodies
            .0
            .borrow()
            .iter()
            .any(|known| core::ptr::eq(*known, meta))
    }

    /// Says that a file which imports `uri` has the types of `imported`
    /// too: `import QtQuick` is also `QtQml`. What reads QML before the
    /// engine does asks it which names an import gives, and so does the
    /// engine for a type its own module does not have.
    pub fn register_import(&self, uri: &str, imported: &str) {
        let imports = self.extension::<Imports>();
        let mut imports = imports.0.borrow_mut();
        if !imports.iter().any(|(a, b)| a == uri && b == imported) {
            imports.push((uri.to_owned(), imported.to_owned()));
        }
    }

    /// Says that a file which imports `uri` has the types of `imported`, in
    /// place of what was said of `uri` before: a crate of further styles
    /// registers a style over a partial one of the same name that another
    /// style stands behind.
    pub fn register_imports_over(&self, uri: &str, imported: &[&str]) {
        self.extension::<Imports>()
            .0
            .borrow_mut()
            .retain(|(module, _)| module != uri);
        for imported in imported {
            self.register_import(uri, imported);
        }
    }

    /// The modules that come with `uri` ([`Engine::register_import`]), in
    /// the order they were named.
    pub fn imports_of(&self, uri: &str) -> Vec<String> {
        let imports = self.extension::<Imports>();
        let imports = imports.0.borrow();
        imports
            .iter()
            .filter(|(module, _)| module == uri)
            .map(|(_, imported)| imported.clone())
            .collect()
    }

    /// What `found` says of the first module that has it: `uri`, then those
    /// that come with it, however far.
    pub(crate) fn brought<T>(
        &self,
        uri: &str,
        found: &mut dyn FnMut(&str) -> Option<T>,
    ) -> Option<T> {
        // The compiler's name for the types a file has without an import.
        let uri = if uri == "QML" { "QtQml" } else { uri };
        if let Some(found) = found(uri) {
            return Some(found);
        }
        let mut asked = vec![uri.to_owned()];
        let mut next = 0;
        while let Some(module) = asked.get(next) {
            for brought in self.imports_of(module) {
                if asked.contains(&brought) {
                    continue;
                }
                if let Some(found) = found(&brought) {
                    return Some(found);
                }
                asked.push(brought);
            }
            next += 1;
        }
        None
    }

    /// Every value type of this engine with its members: the built-in ones
    /// ([`VALUE_TYPES`]) and those its modules registered
    /// ([`Engine::register_value_type`]). This is where a table learns what
    /// a file may give a member of a value, and what it may not.
    pub fn described_values(&self) -> Vec<DescribedValue> {
        let built_in = VALUE_TYPES.iter().map(|value| {
            let of = |is_readonly: bool| {
                move |&(name, ty): &(&'static str, &'static str)| DescribedMember {
                    name,
                    ty,
                    is_readonly,
                }
            };
            DescribedValue {
                module: value.module.to_owned(),
                name: (value.tag)().name(),
                members: value
                    .members
                    .iter()
                    .map(of(false))
                    .chain(value.readonly.iter().map(of(true)))
                    .collect(),
                methods: Vec::new(),
            }
        });
        let of_modules = self.value_types().into_iter().map(|ty| {
            let value = CustomValue::default_of(ty);
            DescribedValue {
                module: ty.module().to_owned(),
                name: ty.name().to_owned(),
                members: ty
                    .members()
                    .iter()
                    .filter(|member| member.shown)
                    .map(|member| {
                        // The type itself says what it takes: one it works
                        // out may be written too (a rectangle's `center`),
                        // and one it keeps may not be (a link's `page`).
                        let now = value.member(member.name).unwrap_or_default();
                        DescribedMember {
                            name: member.name,
                            ty: member.ty,
                            is_readonly: ty.with(&value, member.name, &now).is_none(),
                        }
                    })
                    .collect(),
                methods: ty.methods().to_vec(),
            }
        });
        built_in.chain(of_modules).collect()
    }

    /// The library file behind the type `name` of `module`
    /// ([`Engine::register_file_type`]), when that type is written in QML.
    pub fn qml_type_file(&self, module: &str, name: &str) -> Option<String> {
        self.qml_type_key(module, name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::Value;

    /// The list above is what a table is written from; the code that takes
    /// `font.bold: true` is the truth of it.
    #[test]
    fn the_members_listed_are_the_ones_a_value_takes() {
        let every: Vec<&str> = VALUE_TYPES
            .iter()
            .flat_map(|ty| ty.members.iter().chain(ty.readonly))
            .map(|(name, _)| *name)
            .chain(["nothing", "length"])
            .collect();
        for ty in VALUE_TYPES {
            let tag = (ty.tag)();
            for name in &every {
                let listed = ty.members.iter().any(|(member, _)| member == name);
                // Each takes a number but the maps of a font.
                let taken = [Value::Int(1), Value::list(Vec::new())]
                    .iter()
                    .any(|v| Value::Undefined.with_member(&tag, name, v).is_some());
                assert_eq!(listed, taken, "{}.{name}", tag.name());
            }
        }
    }

    #[test]
    fn a_member_that_is_only_read_is_shown() {
        for ty in VALUE_TYPES {
            let value = (ty.tag)().default_value();
            for (name, _) in ty.readonly {
                assert!(value.member(name).is_some(), "{name}");
            }
        }
    }

    /// `Font` is the type of `QtQuick` with the enums of `font`.
    #[test]
    fn a_member_is_of_a_value_type() {
        let names: Vec<String> = VALUE_TYPES.iter().map(|ty| (ty.tag)().name()).collect();
        for ty in VALUE_TYPES {
            for (member, of) in ty.members.iter().chain(ty.readonly) {
                let known = names.iter().any(|name| name == of) || of.starts_with("Font.");
                assert!(known, "{member}: {of}");
            }
        }
    }

    #[test]
    fn every_key_of_the_namespace_is_in_one_enum() {
        let enums = qt_namespace();
        assert!(
            enums
                .iter()
                .any(|e| e.name == "Alignment" && e.alias == "AlignmentFlag")
        );
        let unnamed: Vec<_> = enums.iter().filter(|e| e.name.is_empty()).collect();
        assert_eq!(unnamed.len(), 1);
        assert!(unnamed[0].keys.iter().any(|(key, _)| *key == "Key_Return"));
        // What an enum lists by name is not listed again without one.
        assert!(!unnamed[0].keys.iter().any(|(key, _)| *key == "AlignLeft"));
    }

    #[test]
    fn a_connections_and_a_list_element_take_more_than_their_members() {
        use crate::LjosType;
        let engine = Engine::new();
        assert!(engine.has_open_body(crate::Connections::static_meta()));
        assert!(engine.has_open_body(crate::ListElement::static_meta()));
        assert!(!engine.has_open_body(crate::ListModel::static_meta()));
        assert!(!engine.has_open_body(crate::QtObject::static_meta()));
    }

    #[test]
    fn a_module_names_what_comes_with_it() {
        let engine = Engine::new();
        engine.register_import("A", "B");
        engine.register_import("A", "C");
        engine.register_import("A", "B");
        assert_eq!(engine.imports_of("A"), ["B", "C"]);
        assert!(engine.imports_of("B").is_empty());
    }
}
