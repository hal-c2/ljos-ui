//! What the types are that no QML file of the project declares.
//!
//! `Item`, `Timer` and `ListView` are not QML files: they are whatever the
//! runtime provides. Which members they have is the runtime's to say, so the
//! front end asks a [`TypeOracle`]. [`QtTypeOracle`] answers from the table
//! [`qt_types`] was built with: Qt's description of its own types where the
//! build has one, which is what a file written for Qt expects, and Ljós's
//! description of the types it implements where it has not.

use std::fmt;
use std::sync::Arc;

/// The types a runtime provides, by the modules that export them.
///
/// Every lookup on a type also sees what it inherits: a `Rectangle` has the
/// `width` of an `Item`.
pub trait TypeOracle {
    /// A handle to one type. Equal handles are the same type.
    type Type: Copy + Eq + fmt::Debug;

    /// Whether `uri` is a module the oracle knows.
    fn has_module(&self, uri: &str) -> bool;

    /// The type `name` is in a file that imports the module `uri`: one of the
    /// module's own, or of a module that comes with it.
    fn module_type(&self, uri: &str, name: &str) -> Option<Self::Type>;

    /// The type the table calls `class`: what one of its descriptions says a
    /// signal hands (`QQuickDragEvent`), a type no module may export
    /// (`QtQuick.PinchEvent`). No file names a type so. None where the oracle
    /// describes no such class.
    fn type_of_class(&self, _class: &str) -> Option<Self::Type> {
        None
    }

    /// Every name [`module_type`](Self::module_type) finds a type of `uri`
    /// the runtime has by: what a script may ask an import name for with a
    /// key that is only known when it runs (`Q[name]`). A type that is only
    /// described is left out, so what is compiled is the same whichever
    /// descriptions the build has. An oracle that cannot tell lists none,
    /// and such a key then finds nothing.
    fn type_names(&self, _uri: &str) -> Vec<String> {
        Vec::new()
    }

    /// Whether the module `uri` has its type `name` only through a module
    /// that comes with it, as `QtQuick` has `QtQml`'s `Timer` and
    /// `QtQuick.Controls` a style's `Button`: of two imports with a type of
    /// one name, Qt takes the one that has it itself. An oracle that cannot
    /// tell says each type is its module's own.
    fn only_brings(&self, _uri: &str, _name: &str) -> bool {
        false
    }

    /// The type's name, for messages.
    fn name(&self, ty: Self::Type) -> &str;

    /// What the front end treats specially about the type, if anything.
    fn special(&self, ty: Self::Type) -> Option<Special>;

    /// The type is one object, there before it is named (`pragma Singleton`,
    /// `QML_SINGLETON`).
    fn is_singleton(&self, ty: Self::Type) -> bool;

    /// Whether a file may make one (`Flow { }`); a type that only holds
    /// enums (`ColorScheme`) may not. An oracle that cannot tell says it
    /// may.
    fn is_creatable(&self, _ty: Self::Type) -> bool {
        true
    }

    /// The type is a QML file of its module's (`Colors.qml`), not one the
    /// runtime implements. A singleton written so is one object that no
    /// file may declare again (Qt: "Composite Singleton Type … is not
    /// creatable"), and that is the question this answers: ask it of a
    /// type [`is_singleton`](Self::is_singleton) holds for. Of any other
    /// type an oracle may not know: [`QtTypeOracle`] knows every file of
    /// its table, but an engine's oracle knows a library's file only by its
    /// `pragma Singleton`. An oracle that cannot tell says it is not.
    fn is_file(&self, _ty: Self::Type) -> bool {
        false
    }

    fn property(&self, ty: Self::Type, name: &str) -> Option<Property<Self::Type>>;

    /// The names a handler of the signal `name` may call its arguments; None
    /// when the type has no such signal. A property's change signal is one.
    fn signal(&self, ty: Self::Type, name: &str) -> Option<Vec<String>>;

    fn has_method(&self, ty: Self::Type, name: &str) -> bool;

    /// What the method `name` gives, as a type is written (`real`), when the
    /// table says; None when it does not, and the method gives `unknown`.
    fn method_returns(&self, _ty: Self::Type, _name: &str) -> Option<String> {
        None
    }

    /// The property objects written inside one of the type go to.
    fn default_property(&self, ty: Self::Type) -> Option<&str>;

    /// The type of `Name.` written on another object: `Layout.fillWidth` is a
    /// property of what `Layout` attaches.
    fn attached(&self, ty: Self::Type) -> Option<Self::Type>;

    /// Whether the type attaches nothing, so that `Name.member` written on
    /// another object is no property. Where this is false and
    /// [`attached`](Self::attached) has nothing, it attaches what the
    /// runtime does not build. There is no default: the obvious one, that
    /// `attached` has nothing, is wrong of such a type.
    fn attaches_nothing(&self, ty: Self::Type) -> bool;

    /// Whether `Type.key`, or `Type.scope.key` with `scope`, is a key of an
    /// enum of the type.
    fn has_enum_key(&self, ty: Self::Type, scope: Option<&str>, key: &str) -> bool;

    /// Whether `Type.name` is an enum of the type, of `Type.name.Key`.
    fn has_enum(&self, ty: Self::Type, name: &str) -> bool;

    /// The type the enum `name` of `ty` is named by: the nearest of `ty`
    /// and the types it is built on that declares the enum itself. A type
    /// may declare an enum its base has again, with other keys
    /// (`TextEdit.HAlignment` justifies, the base both editors share does
    /// not); a property it inherits that holds the enum then holds its
    /// own. An oracle that cannot tell a declared enum from an inherited
    /// one names it by the farthest type that has it.
    fn enum_home(&self, ty: Self::Type, name: &str) -> Option<Self::Type> {
        if !self.has_enum(ty, name) {
            return None;
        }
        let mut home = ty;
        let mut at = ty;
        while let Some(next) = self.prototype(at) {
            if self.has_enum(next, name) {
                home = next;
            }
            at = next;
        }
        Some(home)
    }

    /// Whether a property that holds the enum `name` of the type holds
    /// several keys at once (`Qt.Alignment`), so that a string written for
    /// it may name more than one. An oracle that cannot tell says it may.
    fn enum_is_flags(&self, _ty: Self::Type, _name: &str) -> bool {
        true
    }

    /// The keys of the plain enum `name` of the type, so a `match` that
    /// gives each a case covers it. `None` for flags, whose keys combine,
    /// and where the oracle cannot tell.
    fn plain_enum_keys(&self, _ty: Self::Type, _name: &str) -> Option<Vec<String>> {
        None
    }

    /// The properties whoever makes an object of the type has to set.
    fn required(&self, ty: Self::Type) -> Vec<String>;

    /// Whether some type has a member called `name`: a name that is most
    /// likely that member wherever it is written.
    fn is_member_name(&self, name: &str) -> bool;

    /// The type of a property's value as the runtime names it: `color`,
    /// `QColor`, `int`. Whether it is a list or read-only is in the
    /// [`Property`]. None when the oracle does not say; a back end then lets
    /// the runtime decide (a colour stays a string).
    fn property_type(&self, _ty: Self::Type, _name: &str) -> Option<String> {
        None
    }

    /// The number of `Type.key` (`Type.scope.key`). None when the key has no
    /// number the oracle knows, which is not the same as no key: that is
    /// [`has_enum_key`](Self::has_enum_key).
    fn enum_value(&self, _ty: Self::Type, _scope: Option<&str>, _key: &str) -> Option<i64> {
        None
    }

    /// The module that has the type, where it differs from the one a file
    /// imports it by (`Timer` is `QtQml`'s, imported with `QtQuick`).
    fn module(&self, _ty: Self::Type) -> Option<String> {
        None
    }

    /// Whether the oracle lists every member of the type. A name it does not
    /// have is then not a member; where this is false (a type the runtime
    /// writes in QML and describes only in part, a type that reads its body
    /// itself) it may be.
    fn members_known(&self, _ty: Self::Type) -> bool {
        true
    }

    /// Whether a name written as a member of the type that it does not
    /// have is an error where it is written, not something left for the
    /// running program to find. The oracle says so of a type it describes
    /// in full, as Qt's table does every type whose members it lists, and
    /// an application's native type, whose members are all registered. Qt
    /// fails to make an object a file binds such a name on.
    fn members_checked(&self, _ty: Self::Type) -> bool {
        false
    }

    /// Whether a script that reads `Type.member` or `Singleton.member` of
    /// what the type does not have is an error where it is written. Qt
    /// reads such a name of its own types as `undefined`, and a file that
    /// asks `typeof Text.Nowhere` loads; an application's native type,
    /// described in full, says the name is wrong.
    fn reads_checked(&self, ty: Self::Type) -> bool {
        self.members_checked(ty)
    }

    /// Whether the runtime has no member of the type but those the oracle
    /// lists. A program that runs then refuses a file that gives it
    /// another, also where that is only a warning in a file that is
    /// checked ([`members_warned`](Self::members_warned)).
    fn members_complete(&self, ty: Self::Type) -> bool {
        self.members_checked(ty)
    }

    /// Whether such a name is a warning where it is written: the oracle
    /// lists every member the runtime has, but not every member QML may
    /// name (Ljós's own description of a Qt type, which may lack what Qt
    /// has).
    fn members_warned(&self, _ty: Self::Type) -> bool {
        false
    }

    /// Whether the type is a part of a module the runtime implements that
    /// the runtime's description of that module does not list: a file of
    /// Qt's that only Qt's table names. Its members are not known, so a
    /// name written bare in one of its bindings is looked up around it, and
    /// the runtime cannot make it. The compiler warns where it is written.
    fn is_unlisted(&self, _ty: Self::Type) -> bool {
        false
    }

    /// Whether the runtime gives `ty` a member called `name` that the
    /// description of `ty` does not list: what a back end adds to one of
    /// Qt's types. Such a name is not reported as missing.
    fn adds_member(&self, _ty: Self::Type, _name: &str) -> bool {
        false
    }

    /// The types that describe what the runtime adds to `ty`, nearest
    /// first, each read without what it inherits: of a member
    /// [`adds_member`](Self::adds_member) answers for, what it holds or
    /// gives. Empty where nothing is added.
    fn additions(&self, _ty: Self::Type) -> Vec<Self::Type> {
        Vec::new()
    }

    /// What a message about `name`, a type that no import of the file has,
    /// should add: set when the oracle cannot tell a type nobody has from
    /// one it was not told about.
    fn unknown_type_note(&self, _name: &str) -> Option<&'static str> {
        None
    }

    /// Whether the module `uri` is one the runtime does not have and whose
    /// types stand in as an empty `Item` of `QtQuick`: a name of it that is
    /// nothing else the file imports is such an Item, and what only the
    /// missing type has is left out.
    fn stands_in(&self, _uri: &str) -> bool {
        false
    }

    /// Whether the runtime builds part of `uri`, a module that
    /// [`stands_in`](Self::stands_in): then a file that imports it loses
    /// nothing unless it names a type of it that stands in, and it is that
    /// name that is told, not the import.
    fn builds_part_of(&self, _uri: &str) -> bool {
        false
    }

    /// Of the modules the runtime [`builds_part_of`](Self::builds_part_of),
    /// the one below `uri` that has a type `name` the runtime builds:
    /// `QtQuick3D.AssetUtils` for `RuntimeLoader` and `QtQuick3D`.
    fn has_below(&self, _uri: &str, _name: &str) -> Option<&str> {
        None
    }

    /// Whether the type `name` of such a module is an Item where it is
    /// written, placed as one; otherwise it keeps nothing of the Item but
    /// its name, its children and what the file declares on it.
    fn stands_in_as_item(&self, _name: &str) -> bool {
        true
    }

    /// Whether the runtime builds `ty`: of a module that stands in, a type
    /// it builds is itself, not an empty `Item`. An oracle that cannot tell
    /// says it does not.
    fn is_built(&self, _ty: Self::Type) -> bool {
        false
    }

    /// Whether the property `name` of the type holds one object, not a
    /// value: what is written for it is an object or `null`, never a
    /// number or a string. An oracle that cannot tell says it does not.
    fn holds_object(&self, _ty: Self::Type, _name: &str) -> bool {
        false
    }

    /// Whether the property `name` of the type holds something in every
    /// object of it: a value with members, or an object the runtime makes
    /// with the one it is of (`anchors`, `layer`).
    fn always_holds(&self, ty: Self::Type, name: &str) -> bool {
        always_holds_as_described(self, ty, name)
    }

    /// The class Qt's messages name the type by (`QQuickItem` for `Item`),
    /// where the oracle knows it.
    fn class_name(&self, _ty: Self::Type) -> Option<&str> {
        None
    }

    /// The type `ty` is built on, where the oracle knows it: what a value
    /// of it may also be taken as.
    fn prototype(&self, _ty: Self::Type) -> Option<Self::Type> {
        None
    }

    /// The type `ty` is as a type, where that is the one it is built on
    /// (a style's `AbstractButton` file only sizes the template every
    /// button is built on): an object of that type goes where a `ty` is
    /// wanted.
    fn template(&self, _ty: Self::Type) -> Option<Self::Type> {
        None
    }

    /// The type of the table a native type is built on, whose members it
    /// has under the table's names (an application's `Item` subclass
    /// extends `Item`). None for a type of the table, and where the oracle
    /// does not know.
    fn toolkit_base(&self, _ty: Self::Type) -> Option<Self::Type> {
        None
    }

    /// The type of each argument of the signal, as the table writes it, in
    /// the order of [`signal`](Self::signal)'s names. None where the table
    /// has no types for it.
    fn signal_types(&self, _ty: Self::Type, _name: &str) -> Option<Vec<String>> {
        None
    }

    /// Whether a value of the type is copied, not referred to: `font`,
    /// `point`.
    fn is_value(&self, _ty: Self::Type) -> bool {
        false
    }
}

/// [`TypeOracle::always_holds`] as the oracle's description of the property
/// has it: what the runtime makes with an object is read-only and final.
pub fn always_holds_as_described<O: TypeOracle + ?Sized>(
    oracle: &O,
    ty: O::Type,
    name: &str,
) -> bool {
    oracle.property(ty, name).is_some_and(|property| {
        let is_value =
            |value| oracle.is_value(value) && !crate::paths::is_plain(oracle.name(value));
        property.is_readonly && property.is_final
            || !property.is_list && property.value.is_some_and(is_value)
    })
}

/// The message for `name`, which is written as a type and is none of
/// anything the file imports.
pub fn unknown_type<O: TypeOracle>(oracle: &O, name: &str) -> String {
    let last = name.rsplit('.').next().unwrap_or(name);
    match oracle.unknown_type_note(last) {
        Some(note) => format!("`{name}` is not a type of anything the file imports ({note})"),
        None => format!("`{name}` is not a type of anything the file imports"),
    }
}

/// Types whose objects change how the objects around them are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Special {
    /// `Component { }`: what is in it is a template, made later.
    Component,
    /// What it is given are bindings of its `target`'s.
    PropertyChanges,
    /// What it gives `anchors` are anchors of its `target`'s.
    AnchorChanges,
    /// Its handlers are of its `target`'s signals.
    Connections,
}

/// What a property is, as far as reading what is written in it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Property<T> {
    /// What is written there is a template, not an object: a `delegate`.
    pub is_component: bool,
    /// A path written there is taken from the file it is written in.
    pub is_url: bool,
    /// What is written there is text, also where it reads as a path.
    pub is_text: bool,
    /// What is written there is run when its time comes and worth nothing
    /// until then: the `script` of a ScriptAction or a StateChangeScript.
    pub is_script: bool,
    /// A key of an enum written there is a constant, not a name to look
    /// up: the property holds an enum or an `int`.
    pub takes_key: bool,
    /// An object written there is a list of one.
    pub is_list: bool,
    pub is_readonly: bool,
    /// No type deriving from the one that has it may declare a member of
    /// its name.
    pub is_final: bool,
    /// Giving it `undefined` resets it, as a size goes back to its implicit
    /// size and an anchor is taken away: it is written `reset` in the table.
    pub has_reset: bool,
    /// The type of the value, for what is under it: `font.bold`.
    pub value: Option<T>,
}

impl<T> Property<T> {
    /// A property a QML file declares, by the type it is declared with.
    pub fn declared(type_name: &str, is_list: bool, is_readonly: bool) -> Self {
        Property {
            is_component: type_name == "Component" && !is_list,
            is_url: type_name == "url" && !is_list,
            is_text: type_name == "string" && !is_list,
            is_script: false,
            takes_key: type_name == "int" && !is_list,
            is_list,
            is_readonly,
            is_final: false,
            has_reset: false,
            value: None,
        }
    }

    /// The property with its value's type given another way.
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Property<U> {
        Property {
            is_component: self.is_component,
            is_url: self.is_url,
            is_text: self.is_text,
            is_script: self.is_script,
            takes_key: self.takes_key,
            is_list: self.is_list,
            is_readonly: self.is_readonly,
            is_final: self.is_final,
            has_reset: self.has_reset,
            value: self.value.map(f),
        }
    }
}

/// The types of the table [`qt_types`] was built with: Qt's own description
/// of its types, and Ljós's of the modules Qt's does not describe. In a
/// build without Qt's table that is every module Ljós implements, and
/// nothing else: a type Qt has and Ljós has not is then unknown
/// ([`TypeOracle::unknown_type_note`]).
#[derive(Debug, Clone, Copy, Default)]
pub struct QtTypeOracle;

/// One type of the table. Two are equal when they are the same entry of
/// it.
#[derive(Clone, Copy)]
pub struct QtType(pub &'static qt_types::Type);

impl PartialEq for QtType {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl Eq for QtType {}

impl fmt::Debug for QtType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "QtType({})", self.0.class)
    }
}

/// The pseudo-module Qt's table has the types every file has in.
const BUILTINS: &str = "QML";

impl TypeOracle for QtTypeOracle {
    type Type = QtType;

    fn has_module(&self, uri: &str) -> bool {
        qt_types::module(uri).is_some()
    }

    fn module_type(&self, uri: &str, name: &str) -> Option<QtType> {
        qt_types::module(uri)?.type_named(name).map(QtType)
    }

    fn type_names(&self, uri: &str) -> Vec<String> {
        let names = qt_types::built_names(uri).into_iter();
        names.map(str::to_string).collect()
    }

    fn only_brings(&self, uri: &str, name: &str) -> bool {
        qt_types::module(uri)
            .is_some_and(|module| module.type_named(name).is_some() && module.only_brings(name))
    }

    fn name(&self, ty: QtType) -> &str {
        if ty.0.name.is_empty() {
            ty.0.class
        } else {
            ty.0.name
        }
    }

    fn special(&self, ty: QtType) -> Option<Special> {
        // A style's QML file is its own class: what it is underneath is
        // what it inherits.
        // The class is Qt's in Qt's table and Ljós's in its own.
        use qt_types::class;
        let kinds = [
            (class::COMPONENT, Special::Component),
            (class::PROPERTY_CHANGES, Special::PropertyChanges),
            (class::ANCHOR_CHANGES, Special::AnchorChanges),
            (class::CONNECTIONS, Special::Connections),
        ];
        let mut ty = Some(ty.0);
        while let Some(found) = ty {
            if let Some((_, special)) = kinds.iter().find(|(of, _)| of.contains(&found.class)) {
                return Some(*special);
            }
            ty = found.prototype();
        }
        None
    }

    fn is_singleton(&self, ty: QtType) -> bool {
        ty.0.is_built_singleton()
    }

    fn is_creatable(&self, ty: QtType) -> bool {
        ty.0.is_creatable
    }

    fn is_file(&self, ty: QtType) -> bool {
        ty.0.qml_file.is_some()
    }

    fn property(&self, ty: QtType, name: &str) -> Option<Property<QtType>> {
        let mut property = ty.0.property(name).map(qt_property)?;
        property.is_final &= ty.0.is_final_property(name);
        Some(property)
    }

    fn signal(&self, ty: QtType, name: &str) -> Option<Vec<String>> {
        let signal = ty.0.signal(name)?;
        Some(
            signal
                .parameters
                .iter()
                .map(|name| (*name).to_string())
                .collect(),
        )
    }

    fn has_method(&self, ty: QtType, name: &str) -> bool {
        ty.0.has_method(name)
    }

    fn method_returns(&self, ty: QtType, name: &str) -> Option<String> {
        ty.0.method_returns(name).map(str::to_string)
    }

    fn default_property(&self, ty: QtType) -> Option<&str> {
        ty.0.default_property()
    }

    fn attached(&self, ty: QtType) -> Option<QtType> {
        ty.0.built_attached().map(QtType)
    }

    fn attaches_nothing(&self, ty: QtType) -> bool {
        // What Qt attaches and Ljós does not build (`FlexboxLayout`) is there.
        ty.0.attached().is_none()
    }

    fn has_enum_key(&self, ty: QtType, scope: Option<&str>, key: &str) -> bool {
        match scope {
            Some(scope) => ty.0.scoped_enum_value(scope, key).is_some(),
            None => ty.0.enum_value(key).is_some(),
        }
    }

    fn has_enum(&self, ty: QtType, name: &str) -> bool {
        self.enum_home(ty, name).is_some()
    }

    fn enum_home(&self, ty: QtType, name: &str) -> Option<QtType> {
        let declares = |ty: &'static qt_types::Type| {
            ty.enums
                .iter()
                .any(|enumeration| enumeration.name == name || enumeration.alias == Some(name))
        };
        let start = ty;
        let mut ty = Some(ty.0);
        while let Some(found) = ty {
            // An enum of the class the type is extended with is the type's
            // own (`Accessible.Role`, of the `QAccessible` namespace).
            if declares(found) || found.enum_extension().is_some_and(declares) {
                return Some(QtType(found));
            }
            ty = found.prototype();
        }
        // An enum only Ljós's own description of the type has is the
        // type's: the runtime adds it (`Locale.Format`).
        start.0.adds_enum(name).then_some(start)
    }

    fn enum_is_flags(&self, ty: QtType, name: &str) -> bool {
        ty.0.enum_is_flags(name).unwrap_or(false)
    }

    fn plain_enum_keys(&self, ty: QtType, name: &str) -> Option<Vec<String>> {
        if ty.0.enum_is_flags(name)? {
            return None;
        }
        let keys = ty.0.enum_keys(name)?;
        Some(keys.into_iter().map(str::to_string).collect())
    }

    fn required(&self, ty: QtType) -> Vec<String> {
        let mut required: Vec<String> = Vec::new();
        let mut ty = Some(ty.0);
        while let Some(found) = ty {
            for property in found
                .properties
                .iter()
                .filter(|property| property.is_required)
            {
                if !required.iter().any(|name| name == property.name) {
                    required.push(property.name.to_string());
                }
            }
            ty = found.prototype();
        }
        required
    }

    fn is_member_name(&self, name: &str) -> bool {
        qt_types::is_member_name(name)
    }

    fn property_type(&self, ty: QtType, name: &str) -> Option<String> {
        let property = ty.0.property(name)?;
        // A value type of Ljós's own description is named as QML names it
        // (`color`), which is what the runtime calls it too.
        let value = property
            .value_type()
            .filter(|value| value.is_own && value.is_value);
        Some(
            value
                .map_or(property.type_name, |value| value.name)
                .to_string(),
        )
    }

    fn enum_value(&self, ty: QtType, scope: Option<&str>, key: &str) -> Option<i64> {
        // Ljós's number with either table, so that a file's IR, and the key
        // its compiled code is matched by, is the same whichever table the
        // build reads.
        ty.0.enum_number(scope, key)
    }

    fn module(&self, ty: QtType) -> Option<String> {
        // Where the two tables put a type in different modules, it is named
        // by Ljós's own (`Easing` is `QtQuick`'s), and Qt's pseudo-module
        // `QML` of the types every file has (`Component`, `Qt`) is `QtQml`,
        // which brings them, so that a file's IR, and the key its compiled
        // code is matched by, is the same whichever table the build reads.
        if let Some(own) = ty.0.own_module() {
            return Some(own.to_string());
        }
        match ty.0.module {
            "" => None,
            BUILTINS => Some("QtQml".to_string()),
            module => Some(module.to_string()),
        }
    }

    fn members_known(&self, ty: QtType) -> bool {
        // A style's QML file is not read, so a type written in QML that no
        // native type stands behind has no members here. `ListElement` and
        // the like are read by a parser of their own: anything may be in them.
        let mut ty = Some(ty.0);
        while let Some(found) = ty {
            if (found.qml_file.is_some() && found.prototype().is_none())
                || found.has_custom_parser
                || qt_types::class::LIST_ELEMENT.contains(&found.class)
            {
                return false;
            }
            ty = found.prototype();
        }
        true
    }

    fn members_checked(&self, ty: QtType) -> bool {
        // Ljós's own table describes what the runtime has, which may lack
        // a member Qt has: a name it does not list may still be right.
        !ty.0.is_own && self.members_known(ty)
    }

    fn members_complete(&self, ty: QtType) -> bool {
        // An object of Ljós's may be given what only Qt has and run
        // without. A value (`font`, `coordinate`) is its members.
        self.members_checked(ty) || (self.members_known(ty) && has_value_members(ty))
    }

    fn members_warned(&self, ty: QtType) -> bool {
        ty.0.is_own && self.members_known(ty)
    }

    fn is_unlisted(&self, ty: QtType) -> bool {
        ty.0.is_unlisted
    }

    fn adds_member(&self, ty: QtType, name: &str) -> bool {
        ty.0.adds(name)
    }

    fn additions(&self, ty: QtType) -> Vec<QtType> {
        ty.0.additions().into_iter().map(QtType).collect()
    }

    fn reads_checked(&self, _ty: QtType) -> bool {
        false
    }

    fn unknown_type_note(&self, name: &str) -> Option<&'static str> {
        // A name another module of the table has is known for what it is:
        // the file lacks an import, and Qt's table would say no more.
        (!qt_types::has_qt_table() && !qt_types::is_type_name(name))
            .then_some(qt_types::WITHOUT_QT_TABLE)
    }

    fn stands_in(&self, uri: &str) -> bool {
        qt_types::stands_in(uri)
    }

    fn stands_in_as_item(&self, name: &str) -> bool {
        qt_types::stands_in_as_item(name)
    }

    fn builds_part_of(&self, uri: &str) -> bool {
        qt_types::builds_part_of(uri)
    }

    fn has_below(&self, uri: &str, name: &str) -> Option<&str> {
        qt_types::PARTLY_BUILT.iter().copied().find(|below| {
            below
                .strip_prefix(uri)
                .is_some_and(|rest| rest.starts_with('.'))
                && self
                    .module_type(below, name)
                    .is_some_and(|ty| self.is_built(ty))
        })
    }

    fn is_built(&self, ty: QtType) -> bool {
        ty.0.is_built
    }

    fn holds_object(&self, ty: QtType, name: &str) -> bool {
        ty.0.property(name)
            .is_some_and(|property| property.is_pointer && !property.is_list)
    }

    fn always_holds(&self, ty: QtType, name: &str) -> bool {
        // What a file gives members through is in its IR, so Ljós's own
        // description says it with either table, and the key its compiled
        // code is matched by is the same whichever the build reads. It is
        // the runtime's word too: Qt's table has a final `currentItem`,
        // which may hold none.
        let holds_value = |property: &'static qt_types::Property| {
            let is_value = |ty: &qt_types::Type| ty.is_value && !crate::paths::is_plain(ty.name);
            !property.is_list && !property.is_pointer && property.value_type().is_some_and(is_value)
        };
        match ty.0.built_property(name) {
            Some(own) => own.is_readonly && own.is_final || holds_value(own),
            // Of a type the two build otherwise (`Window`, a `Rectangle` in
            // Ljós), the own table may have the member on another base.
            None => ty.0.property(name).is_some_and(holds_value),
        }
    }

    fn class_name(&self, ty: QtType) -> Option<&str> {
        // Ljós's own table names a class by its module and QML name, and a
        // type that is a QML file is named by a counter Qt makes up.
        (!ty.0.is_own && ty.0.qml_file.is_none()).then_some(ty.0.class)
    }

    fn prototype(&self, ty: QtType) -> Option<QtType> {
        ty.0.prototype().map(QtType)
    }

    fn template(&self, ty: QtType) -> Option<QtType> {
        ty.0.template().map(QtType)
    }

    fn type_of_class(&self, class: &str) -> Option<QtType> {
        qt_types::type_of_class(class).map(QtType)
    }

    fn signal_types(&self, ty: QtType, name: &str) -> Option<Vec<String>> {
        let signal = ty.0.signal(name)?;
        (signal.parameter_types.len() == signal.parameters.len()).then(|| {
            signal
                .parameter_types
                .iter()
                .map(|name| (*name).to_string())
                .collect()
        })
    }

    fn is_value(&self, ty: QtType) -> bool {
        ty.0.is_value
    }
}

/// Whether the type is a value with members: `font`, not `real` or `var`.
fn has_value_members(ty: QtType) -> bool {
    ty.0.is_value && !ty.0.properties.is_empty()
}

fn qt_property(property: &'static qt_types::Property) -> Property<QtType> {
    use qt_types::class;
    Property {
        is_component: property.is_component,
        is_url: class::URL.contains(&property.type_name) && !property.is_list,
        is_text: class::STRING.contains(&property.type_name) && !property.is_list,
        is_script: property.is_script,
        takes_key: !property.is_list
            && (property.type_name == "int"
                || qt_types::is_enum_name(
                    property
                        .type_name
                        .rsplit("::")
                        .next()
                        .unwrap_or(property.type_name),
                )),
        is_list: property.is_list,
        is_readonly: property.is_readonly,
        is_final: property.is_final,
        has_reset: property.has_reset,
        value: property.value_type().map(QtType),
    }
}

/// One type of an [`AnyOracle`]: of the table of types, or one of the
/// oracle's own, by its number there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnyType {
    Qt(QtType),
    Native(u32),
}

impl AnyType {
    /// The type as the table knows it. The table alone never gives another,
    /// so one here is of some other oracle.
    fn of_table(self) -> QtType {
        match self {
            AnyType::Qt(ty) => ty,
            AnyType::Native(index) => {
                unreachable!("native type {index} is not of the table of types")
            }
        }
    }
}

/// Whichever [`TypeOracle`] a program has, as one type.
///
/// The compiler and the checker ask this one, so a program has them once. A
/// compiler generic over its oracle is built again for each oracle, and
/// again in each crate that names one: the `ljos` CLI had eight.
///
/// Cloning one is cheap: the clones share the oracle.
#[derive(Clone)]
pub struct AnyOracle(Kept);

#[derive(Clone)]
enum Kept {
    /// [`QtTypeOracle`], which most programs have, asked directly.
    Table,
    Shared(Arc<dyn TypeOracle<Type = AnyType> + Send + Sync>),
}

impl AnyOracle {
    /// `oracle`, whose own types are [`AnyType::Native`].
    pub fn new(oracle: impl TypeOracle<Type = AnyType> + Send + Sync + 'static) -> Self {
        AnyOracle(Kept::Shared(Arc::new(oracle)))
    }
}

impl From<QtTypeOracle> for AnyOracle {
    fn from(_: QtTypeOracle) -> Self {
        AnyOracle(Kept::Table)
    }
}

impl From<&QtTypeOracle> for AnyOracle {
    fn from(_: &QtTypeOracle) -> Self {
        AnyOracle(Kept::Table)
    }
}

impl From<&AnyOracle> for AnyOracle {
    fn from(oracle: &AnyOracle) -> Self {
        oracle.clone()
    }
}

impl fmt::Debug for AnyOracle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            Kept::Table => "AnyOracle(the table of types)",
            Kept::Shared(_) => "AnyOracle(an oracle of the program's)",
        })
    }
}

/// The methods of [`TypeOracle`], each asked of the oracle that is kept.
/// `[ty]` says the first argument is a type; what follows `=>` makes the
/// table's answer one of [`AnyType`]'s, where a type is in it.
macro_rules! asked {
    ($(fn $name:ident[$($ty:ident)?]($($arg:ident: $of:ty),*) -> $gives:ty $(=> $any:expr)?;)*) => {
        $(fn $name(&self, $($ty: AnyType,)? $($arg: $of),*) -> $gives {
            match &self.0 {
                Kept::Table => {
                    let answer = QtTypeOracle.$name($($ty.of_table(),)? $($arg),*);
                    $(let answer = $any(answer);)?
                    answer
                }
                Kept::Shared(oracle) => oracle.$name($($ty,)? $($arg),*),
            }
        })*
    };
}

fn any(ty: Option<QtType>) -> Option<AnyType> {
    ty.map(AnyType::Qt)
}

// A method left out would answer the trait's default whatever the oracle
// says.
#[deny(clippy::missing_trait_methods)]
impl TypeOracle for AnyOracle {
    type Type = AnyType;

    asked! {
        fn has_module[](uri: &str) -> bool;
        fn module_type[](uri: &str, name: &str) -> Option<AnyType> => any;
        fn type_of_class[](class: &str) -> Option<AnyType> => any;
        fn type_names[](uri: &str) -> Vec<String>;
        fn only_brings[](uri: &str, name: &str) -> bool;
        fn name[ty]() -> &str;
        fn special[ty]() -> Option<Special>;
        fn is_singleton[ty]() -> bool;
        fn is_creatable[ty]() -> bool;
        fn is_file[ty]() -> bool;
        fn property[ty](name: &str) -> Option<Property<AnyType>>
            => |found: Option<Property<QtType>>| found.map(|property| property.map(AnyType::Qt));
        fn signal[ty](name: &str) -> Option<Vec<String>>;
        fn has_method[ty](name: &str) -> bool;
        fn method_returns[ty](name: &str) -> Option<String>;
        fn default_property[ty]() -> Option<&str>;
        fn attached[ty]() -> Option<AnyType> => any;
        fn attaches_nothing[ty]() -> bool;
        fn has_enum_key[ty](scope: Option<&str>, key: &str) -> bool;
        fn has_enum[ty](name: &str) -> bool;
        fn enum_home[ty](name: &str) -> Option<AnyType> => any;
        fn enum_is_flags[ty](name: &str) -> bool;
        fn plain_enum_keys[ty](name: &str) -> Option<Vec<String>>;
        fn required[ty]() -> Vec<String>;
        fn is_member_name[](name: &str) -> bool;
        fn property_type[ty](name: &str) -> Option<String>;
        fn enum_value[ty](scope: Option<&str>, key: &str) -> Option<i64>;
        fn module[ty]() -> Option<String>;
        fn members_known[ty]() -> bool;
        fn members_checked[ty]() -> bool;
        fn reads_checked[ty]() -> bool;
        fn members_complete[ty]() -> bool;
        fn members_warned[ty]() -> bool;
        fn is_unlisted[ty]() -> bool;
        fn adds_member[ty](name: &str) -> bool;
        fn additions[ty]() -> Vec<AnyType>
            => |added: Vec<QtType>| added.into_iter().map(AnyType::Qt).collect::<Vec<_>>();
        fn unknown_type_note[](name: &str) -> Option<&'static str>;
        fn stands_in[](uri: &str) -> bool;
        fn builds_part_of[](uri: &str) -> bool;
        fn has_below[](uri: &str, name: &str) -> Option<&str>;
        fn stands_in_as_item[](name: &str) -> bool;
        fn is_built[ty]() -> bool;
        fn holds_object[ty](name: &str) -> bool;
        fn always_holds[ty](name: &str) -> bool;
        fn class_name[ty]() -> Option<&str>;
        fn prototype[ty]() -> Option<AnyType> => any;
        fn template[ty]() -> Option<AnyType> => any;
        fn toolkit_base[ty]() -> Option<AnyType> => any;
        fn signal_types[ty](name: &str) -> Option<Vec<String>>;
        fn is_value[ty]() -> bool;
    }
}
