//! A small, hand-written runtime for the tests: enough types to compile the
//! files they write, the same with or without a local Qt.

use ljos_front::{AnyOracle, AnyType, Property, Special, TypeOracle};

#[derive(Default)]
struct Ty {
    name: &'static str,
    module: &'static str,
    prototype: Option<&'static str>,
    special: Option<Special>,
    singleton: bool,
    /// name, the runtime's type name, the type of what is under it
    properties: Vec<(&'static str, &'static str, Option<&'static str>)>,
    signals: Vec<(&'static str, Vec<&'static str>)>,
    methods: Vec<&'static str>,
    /// a method, and the type it gives as the table writes one
    returns: Vec<(&'static str, &'static str)>,
    default: Option<&'static str>,
    attached: Option<&'static str>,
    enums: Vec<(&'static str, Vec<(&'static str, i64)>)>,
    /// the type, in no module, that describes what the runtime adds to this
    /// one, as Ljós's own description of a Qt type is beside Qt's table
    added: Option<&'static str>,
    /// the properties that are lists of their type, as Qt's table writes a
    /// `QStringList` (`QString`, a list)
    lists: Vec<&'static str>,
    /// the properties a file may not give a value, as an implicit size
    readonly: Vec<&'static str>,
    /// its members are not listed in full, as a type a style writes in QML
    loose: bool,
    /// a value that is copied (`font`), whose members are all listed
    value: bool,
}

#[derive(Debug)]
pub struct Runtime {
    types: Vec<Ty>,
}

impl std::fmt::Debug for Ty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name)
    }
}

impl Runtime {
    pub fn new() -> Self {
        let p = |name, ty| (name, ty, None);
        let g = |name, ty, value| (name, ty, Some(value));
        let mut types = vec![
            Ty {
                name: "QtObject",
                module: "QtQml",
                properties: vec![p("objectName", "QString")],
                ..Ty::default()
            },
            Ty {
                name: "Qt",
                module: "QtQml",
                enums: vec![
                    (
                        "AlignmentFlag",
                        vec![("AlignLeft", 1), ("AlignRight", 2), ("AlignHCenter", 4)],
                    ),
                    (
                        "MouseButtons",
                        vec![("LeftButton", 1), ("RightButton", 2), ("MiddleButton", 4)],
                    ),
                ],
                methods: vec!["rgba", "darker"],
                ..Ty::default()
            },
            Ty {
                name: "Component",
                module: "QtQml",
                special: Some(Special::Component),
                attached: Some("ComponentAttached"),
                ..Ty::default()
            },
            Ty {
                name: "ComponentAttached",
                signals: vec![("completed", vec![]), ("destruction", vec![])],
                ..Ty::default()
            },
            Ty {
                name: "Timer",
                module: "QtQml",
                prototype: Some("QtObject"),
                properties: vec![p("interval", "int"), p("running", "bool")],
                signals: vec![("triggered", vec![])],
                ..Ty::default()
            },
            Ty {
                name: "Connections",
                module: "QtQml",
                special: Some(Special::Connections),
                properties: vec![p("target", "QObject*")],
                ..Ty::default()
            },
            Ty {
                name: "State",
                module: "QtQuick",
                prototype: Some("QtObject"),
                properties: vec![p("name", "QString"), p("changes", "QQuickStateOperation*")],
                default: Some("changes"),
                ..Ty::default()
            },
            Ty {
                name: "PropertyChanges",
                module: "QtQuick",
                special: Some(Special::PropertyChanges),
                properties: vec![p("target", "QObject*")],
                ..Ty::default()
            },
            Ty {
                name: "Item",
                module: "QtQuick",
                prototype: Some("QtObject"),
                properties: vec![
                    p("width", "double"),
                    p("height", "double"),
                    p("x", "double"),
                    p("opacity", "double"),
                    g("parent", "QQuickItem*", "Item"),
                    p("visible", "bool"),
                    p("focus", "bool"),
                    p("data", "QObject*"),
                    g("anchors", "QQuickAnchors*", "Anchors"),
                    g("childrenRect", "QRectF", "rect"),
                    p("state", "QString"),
                    p("states", "QQuickState*"),
                    p("transformOrigin", "TransformOrigin"),
                ],
                signals: vec![("widthChanged", vec![])],
                methods: vec!["forceActiveFocus"],
                default: Some("data"),
                enums: vec![("TransformOrigin", vec![("TopLeft", 0), ("Center", 4)])],
                readonly: vec!["anchors", "childrenRect"],
                ..Ty::default()
            },
            Ty {
                name: "Rectangle",
                module: "QtQuick",
                prototype: Some("Item"),
                properties: vec![
                    p("color", "QColor"),
                    g("border", "QQuickPen*", "Pen"),
                    p("radius", "double"),
                ],
                readonly: vec!["border"],
                ..Ty::default()
            },
            Ty {
                name: "DropArea",
                module: "QtQuick",
                prototype: Some("Item"),
                properties: vec![p("keys", "QString")],
                lists: vec!["keys"],
                ..Ty::default()
            },
            Ty {
                name: "Text",
                module: "QtQuick",
                prototype: Some("Item"),
                properties: vec![
                    p("text", "QString"),
                    p("color", "QColor"),
                    g("font", "QFont", "font"),
                    p("horizontalAlignment", "HAlignment"),
                ],
                signals: vec![("linkActivated", vec!["link"])],
                enums: vec![(
                    "HAlignment",
                    vec![("AlignLeft", 1), ("AlignRight", 2), ("AlignHCenter", 4)],
                )],
                ..Ty::default()
            },
            Ty {
                name: "MouseArea",
                module: "QtQuick",
                prototype: Some("Item"),
                properties: vec![
                    p("pressed", "bool"),
                    p("acceptedButtons", "Qt::MouseButtons"),
                ],
                signals: vec![("clicked", vec!["mouse"]), ("pressed", vec!["mouse"])],
                ..Ty::default()
            },
            Ty {
                name: "ListView",
                module: "QtQuick",
                prototype: Some("Item"),
                properties: vec![
                    p("model", "QVariant"),
                    p("delegate", "QQmlComponent*"),
                    p("currentIndex", "int"),
                ],
                attached: Some("ListViewAttached"),
                ..Ty::default()
            },
            Ty {
                name: "ListViewAttached",
                properties: vec![
                    p("isCurrentItem", "bool"),
                    g("view", "QQuickListView*", "ListView"),
                ],
                readonly: vec!["isCurrentItem", "view"],
                ..Ty::default()
            },
            Ty {
                name: "Keys",
                module: "QtQuick",
                attached: Some("KeysAttached"),
                ..Ty::default()
            },
            Ty {
                name: "KeysAttached",
                properties: vec![p("enabled", "bool")],
                signals: vec![("pressed", vec!["event"]), ("released", vec!["event"])],
                ..Ty::default()
            },
            Ty {
                name: "Anchors",
                properties: vec![
                    g("fill", "QQuickItem*", "Item"),
                    p("left", "QQuickAnchorLine"),
                    p("right", "QQuickAnchorLine"),
                    p("margins", "double"),
                ],
                ..Ty::default()
            },
            Ty {
                name: "Pen",
                properties: vec![p("width", "double"), p("color", "QColor")],
                ..Ty::default()
            },
            Ty {
                name: "Font",
                module: "QtQuick",
                enums: vec![(
                    "Capitalization",
                    vec![("MixedCase", 0), ("AllUppercase", 1)],
                )],
                ..Ty::default()
            },
            Ty {
                name: "rect",
                module: "QtQml",
                value: true,
                properties: vec![
                    p("x", "double"),
                    p("y", "double"),
                    p("width", "double"),
                    p("height", "double"),
                    p("left", "double"),
                ],
                readonly: vec!["left"],
                ..Ty::default()
            },
            Ty {
                name: "font",
                module: "QtQuick",
                value: true,
                properties: vec![
                    p("capitalization", "QFontEnums::Capitalization"),
                    p("pixelSize", "int"),
                    p("bold", "bool"),
                    // As Qt's table writes them: a map and a list of anything.
                    p("features", "QVariantMap"),
                    p("fallbacks", "QVariantList"),
                ],
                ..Ty::default()
            },
            Ty {
                name: "Theme",
                module: "Styles",
                singleton: true,
                properties: vec![p("accent", "QColor")],
                ..Ty::default()
            },
        ];
        types.extend([
            // Ljós's own module: a type whose methods say what they give,
            // and one under it that redeclares a method without saying.
            Ty {
                name: "Gauge",
                module: "Ljos.Ui",
                prototype: Some("Item"),
                methods: vec!["level", "label", "spin", "measure", "answer"],
                returns: vec![
                    ("level", "real"),
                    ("label", "string"),
                    ("measure", "Promise<real>"),
                    ("answer", "Promise<var>"),
                ],
                ..Ty::default()
            },
            Ty {
                name: "Dial",
                module: "Ljos.Ui",
                prototype: Some("Gauge"),
                methods: vec!["label"],
                ..Ty::default()
            },
            // A gesture whose signal names only its first argument, as
            // Ljós's table writes `Tap.tapped(eventPoint, _)`.
            Ty {
                name: "Tap",
                module: "Ljos.Ui",
                prototype: Some("QtObject"),
                signals: vec![("tapped", vec!["eventPoint", ""])],
                ..Ty::default()
            },
            // A type whose description lacks what the runtime adds to it,
            // and the description of what it adds.
            Ty {
                name: "Meter",
                module: "Ljos.Ui",
                prototype: Some("Item"),
                added: Some("MeterAdded"),
                ..Ty::default()
            },
            Ty {
                name: "MeterAdded",
                properties: vec![p("notches", "int")],
                methods: vec!["ticks"],
                returns: vec![("ticks", "real")],
                ..Ty::default()
            },
            // QtQml's `Binding`: what is written in it through an id is
            // given to that id's object.
            Ty {
                name: "Binding",
                module: "QtQml",
                prototype: Some("QtObject"),
                properties: vec![
                    p("target", "QObject*"),
                    p("property", "QString"),
                    p("value", "QVariant"),
                    p("when", "bool"),
                ],
                ..Ty::default()
            },
            Ty {
                name: "Behavior",
                module: "QtQuick",
                prototype: Some("QtObject"),
                properties: vec![
                    p("animation", "QQuickAbstractAnimation*"),
                    p("enabled", "bool"),
                ],
                default: Some("animation"),
                ..Ty::default()
            },
            Ty {
                name: "NumberAnimation",
                module: "QtQuick",
                prototype: Some("QtObject"),
                properties: vec![
                    p("target", "QObject*"),
                    p("property", "QString"),
                    p("to", "double"),
                    p("duration", "int"),
                ],
                ..Ty::default()
            },
            // An item whose implicit width it works out itself, and one whose
            // members are not all listed.
            Ty {
                name: "Sized",
                module: "QtQuick",
                prototype: Some("Item"),
                properties: vec![p("implicitWidth", "double")],
                readonly: vec!["implicitWidth"],
                ..Ty::default()
            },
            Ty {
                name: "Loose",
                module: "QtQuick",
                prototype: Some("Item"),
                loose: true,
                ..Ty::default()
            },
            // Ljos.Core's `Worker`, as its table writes it: what it is sent
            // and posts back are `var` until the checker reads its module.
            Ty {
                name: "Worker",
                module: "Ljos.Core",
                prototype: Some("QtObject"),
                properties: vec![
                    p("module", "QString"),
                    p("ready", "bool"),
                    p("error", "QString"),
                ],
                signals: vec![("message", vec!["message"])],
                methods: vec!["postMessage", "terminate"],
                ..Ty::default()
            },
        ]);
        Runtime { types }
    }

    fn named(&self, name: &str) -> Option<usize> {
        self.types.iter().position(|ty| ty.name == name)
    }

    fn chain(&self, ty: usize) -> impl Iterator<Item = &Ty> {
        std::iter::successors(Some(&self.types[ty]), |ty| {
            ty.prototype
                .and_then(|name| self.named(name))
                .map(|i| &self.types[i])
        })
    }

    fn find_property(
        &self,
        ty: usize,
        name: &str,
    ) -> Option<&(&'static str, &'static str, Option<&'static str>)> {
        self.chain(ty)
            .find_map(|ty| ty.properties.iter().find(|property| property.0 == name))
    }
}

impl From<Runtime> for AnyOracle {
    fn from(runtime: Runtime) -> Self {
        AnyOracle::new(runtime)
    }
}

/// The type at `index` of the runtime's, as the compiler holds one.
fn native(index: usize) -> AnyType {
    AnyType::Native(u32::try_from(index).expect("the runtime has a few types"))
}

/// Where in the runtime's types `ty` is.
fn at(ty: AnyType) -> usize {
    match ty {
        AnyType::Native(index) => index as usize,
        AnyType::Qt(ty) => panic!("{ty:?} is a type of the table's"),
    }
}

impl TypeOracle for Runtime {
    type Type = AnyType;

    fn has_module(&self, uri: &str) -> bool {
        self.types.iter().any(|ty| ty.module == uri)
    }

    fn module_type(&self, uri: &str, name: &str) -> Option<AnyType> {
        // QtQuick comes with QtQml, as Qt's does.
        let modules: &[&str] = match uri {
            "QtQuick" => &["QtQuick", "QtQml"],
            "Ljos.Ui" => &["Ljos.Ui", "QtQuick", "QtQml"],
            uri => &[uri][..],
        };
        self.types
            .iter()
            .position(|ty| ty.name == name && !ty.module.is_empty() && modules.contains(&ty.module))
            .map(native)
    }

    fn type_names(&self, uri: &str) -> Vec<String> {
        self.types
            .iter()
            .filter(|ty| self.module_type(uri, ty.name).is_some())
            .map(|ty| ty.name.to_string())
            .collect()
    }

    fn only_brings(&self, uri: &str, name: &str) -> bool {
        uri == "QtQuick"
            && self
                .module_type(uri, name)
                .is_some_and(|ty| self.types[at(ty)].module == "QtQml")
    }

    fn name(&self, ty: AnyType) -> &str {
        self.types[at(ty)].name
    }

    fn special(&self, ty: AnyType) -> Option<Special> {
        self.chain(at(ty)).find_map(|ty| ty.special)
    }

    fn is_singleton(&self, ty: AnyType) -> bool {
        self.types[at(ty)].singleton
    }

    fn members_known(&self, ty: AnyType) -> bool {
        !self.chain(at(ty)).any(|ty| ty.loose)
    }

    // As Ljós's own table has it: a value's members are all there are, and
    // a file that is only checked is warned of another.
    fn members_checked(&self, _: AnyType) -> bool {
        false
    }

    fn members_complete(&self, ty: AnyType) -> bool {
        self.types[at(ty)].value
    }

    fn members_warned(&self, ty: AnyType) -> bool {
        self.types[at(ty)].value
    }

    fn is_value(&self, ty: AnyType) -> bool {
        self.types[at(ty)].value
    }

    fn property(&self, ty: AnyType, name: &str) -> Option<Property<AnyType>> {
        let (_, type_name, value) = self.find_property(at(ty), name)?;
        Some(Property {
            is_component: *type_name == "QQmlComponent*",
            is_url: false,
            is_text: *type_name == "QString",
            is_script: false,
            takes_key: false,
            is_list: self.chain(at(ty)).any(|ty| ty.lists.contains(&name)),
            is_readonly: self.chain(at(ty)).any(|ty| ty.readonly.contains(&name)),
            is_final: false,
            has_reset: false,
            value: value.and_then(|value| self.named(value)).map(native),
        })
    }

    fn holds_object(&self, ty: AnyType, name: &str) -> bool {
        self.find_property(at(ty), name)
            .is_some_and(|(_, type_name, _)| type_name.ends_with('*'))
            && !self.chain(at(ty)).any(|ty| ty.lists.contains(&name))
    }

    fn signal(&self, ty: AnyType, name: &str) -> Option<Vec<String>> {
        let (_, parameters) = self
            .chain(at(ty))
            .find_map(|ty| ty.signals.iter().find(|signal| signal.0 == name))?;
        Some(parameters.iter().map(|name| name.to_string()).collect())
    }

    fn has_method(&self, ty: AnyType, name: &str) -> bool {
        self.chain(at(ty)).any(|ty| ty.methods.contains(&name))
    }

    fn method_returns(&self, ty: AnyType, name: &str) -> Option<String> {
        // From the nearest type that has the method, as Ljós's table is read.
        self.chain(at(ty))
            .find(|ty| ty.methods.contains(&name))
            .and_then(|ty| ty.returns.iter().find(|(m, _)| *m == name))
            .map(|(_, returns)| returns.to_string())
    }

    fn default_property(&self, ty: AnyType) -> Option<&str> {
        self.chain(at(ty)).find_map(|ty| ty.default)
    }

    fn attached(&self, ty: AnyType) -> Option<AnyType> {
        // No type of the runtime's attaches for one built on it.
        self.types[at(ty)]
            .attached
            .and_then(|name| self.named(name))
            .map(native)
    }

    fn attaches_nothing(&self, ty: AnyType) -> bool {
        self.types[at(ty)].attached.is_none()
    }

    fn has_enum_key(&self, ty: AnyType, scope: Option<&str>, key: &str) -> bool {
        self.enum_value(ty, scope, key).is_some()
    }

    fn enum_is_flags(&self, _ty: AnyType, name: &str) -> bool {
        // The one enum of this runtime that holds several keys.
        name == "MouseButtons"
    }

    fn has_enum(&self, ty: AnyType, name: &str) -> bool {
        self.chain(at(ty))
            .any(|ty| ty.enums.iter().any(|(known, _)| *known == name))
    }

    fn required(&self, _ty: AnyType) -> Vec<String> {
        Vec::new()
    }

    fn is_member_name(&self, name: &str) -> bool {
        self.types
            .iter()
            .any(|ty| ty.properties.iter().any(|property| property.0 == name))
    }

    fn property_type(&self, ty: AnyType, name: &str) -> Option<String> {
        self.find_property(at(ty), name).map(|p| p.1.to_string())
    }

    fn enum_value(&self, ty: AnyType, scope: Option<&str>, key: &str) -> Option<i64> {
        self.chain(at(ty)).find_map(|ty| {
            ty.enums
                .iter()
                .filter(|(name, _)| scope.is_none_or(|scope| scope == *name))
                .find_map(|(_, keys)| keys.iter().find(|(k, _)| *k == key).map(|(_, v)| *v))
        })
    }

    fn adds_member(&self, ty: AnyType, name: &str) -> bool {
        self.additions(ty).into_iter().any(|added| {
            let added = &self.types[at(added)];
            added.properties.iter().any(|p| p.0 == name) || added.methods.contains(&name)
        })
    }

    fn additions(&self, ty: AnyType) -> Vec<AnyType> {
        self.chain(at(ty))
            .filter_map(|ty| ty.added)
            .filter_map(|name| self.named(name))
            .map(native)
            .collect()
    }

    fn module(&self, ty: AnyType) -> Option<String> {
        let module = self.types[at(ty)].module;
        (!module.is_empty()).then(|| module.to_string())
    }
}
