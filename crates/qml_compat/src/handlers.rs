//! The names a handler's script has from the signal it handles.
//!
//! `signal picked(string color)` gives `onPicked: shown = color` the name
//! `color` without the script declaring it. It is the signal's argument in
//! the lowered file as in Qt's, whatever member or type of that name the
//! object has, so each pass that reads a script asks here which names those
//! are ([`Bindings::of`](crate::bindings::Bindings::of) takes them).
//!
//! What a file says of its handlers is read once ([`Handlers::of`]). A
//! signal the file does not declare itself is looked up by who knows the
//! rest of the project ([`Scope::signal_parameters`]).
//!
//! [`Scope::signal_parameters`]: crate::scope::Scope::signal_parameters

use std::collections::BTreeMap;

use ljos_syntax::ast::{
    LjosBinding, LjosBindingValue, LjosDocument, LjosMember, LjosObject, LjosPropertyDeclaration,
    LjosSignalDeclaration,
};
use oxc_ast::ast::Expression;

use crate::bindings::Node;

/// The handlers of a file whose scripts declare no parameters of their own,
/// each by where its script starts.
#[derive(Debug, Default)]
pub(crate) struct Handlers {
    by_start: BTreeMap<u32, Handler>,
}

#[derive(Debug)]
pub(crate) struct Handler {
    /// As written, without what it is written on: `onPicked`.
    pub(crate) name: String,
    pub(crate) given: Given,
}

/// The names a handler has from its signal.
#[derive(Debug)]
pub(crate) enum Given {
    /// Those of a signal the file declares; none for a change signal of a
    /// property it declares.
    Names(Vec<String>),
    /// Those of a signal the file does not declare.
    Elsewhere(Elsewhere),
    /// The file does not say whose signal it is: a `target` that is no id
    /// of the file's.
    Unseen,
}

/// A signal a file handles and does not declare.
#[derive(Debug)]
pub(crate) struct Elsewhere {
    /// The type the handler is on, as the file writes it.
    pub(crate) type_name: String,
    /// Whether it is on the object that type attaches (`Keys.onPressed`).
    pub(crate) attached: bool,
    /// The properties from there to the object that has the signal:
    /// `layer` in `layer.onEffectChanged`.
    pub(crate) path: Vec<String>,
    pub(crate) signal: String,
    /// Whether the handler is the object's own, whose members its script
    /// reads: `onTextFormatChanged: f(textFormat)` reads the object's
    /// `textFormat`, and in a `Connections` the signal's.
    pub(crate) on_itself: bool,
}

impl Handlers {
    pub(crate) fn of(document: &LjosDocument<'_>) -> Self {
        let mut components = BTreeMap::new();
        inline_components(&document.root, &mut components);
        let mut reading = Reading {
            components,
            by_start: BTreeMap::new(),
        };
        reading.component(&document.root);
        Handlers {
            by_start: reading.by_start,
        }
    }

    /// The handler `script` is the script of.
    pub(crate) fn handler(&self, script: Node<'_, '_>) -> Option<&Handler> {
        self.by_start.get(&script.start())
    }

    /// The names `script` has from a signal the file itself declares. What
    /// is declared elsewhere is not told, and its names count as read.
    pub(crate) fn declared_here(&self, script: Node<'_, '_>) -> &[String] {
        match self.handler(script).map(|handler| &handler.given) {
            Some(Given::Names(names)) => names,
            Some(Given::Elsewhere(_) | Given::Unseen) | None => &[],
        }
    }
}

/// Every inline component of the file, by name.
fn inline_components<'o, 'a>(
    object: &'o LjosObject<'a>,
    found: &mut BTreeMap<&'a str, &'o LjosObject<'a>>,
) {
    for member in &object.members {
        if let LjosMember::InlineComponent(component) = member {
            found.insert(component.name.name.as_str(), &component.object);
        }
        for object in objects_of(member) {
            inline_components(object, found);
        }
    }
}

/// The objects written in `member`.
fn objects_of<'o, 'a>(member: &'o LjosMember<'a>) -> &'o [LjosObject<'a>] {
    let held = |value: &'o LjosBindingValue<'a>| match value {
        LjosBindingValue::Object(object) => std::slice::from_ref(object),
        LjosBindingValue::Objects(objects) => &objects[..],
        LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => &[],
    };
    match member {
        LjosMember::Object(object) => std::slice::from_ref(object),
        LjosMember::InlineComponent(component) => std::slice::from_ref(&component.object),
        LjosMember::Binding(binding) => held(&binding.value),
        LjosMember::Property(property) => property.value.as_ref().map_or(&[], held),
        LjosMember::Signal(_) | LjosMember::Function(_) | LjosMember::Enum(_) => &[],
    }
}

/// Whether `object` is a group of its owner's properties (`border { … }`,
/// `ScrollBar.vertical { … }`), and no object of its own.
fn is_group(object: &LjosObject<'_>) -> bool {
    object.on.is_none()
        && object
            .type_name
            .last()
            .starts_with(|c: char| c.is_ascii_lowercase())
}

/// Where a handler stands.
#[derive(Clone, Copy)]
struct At<'o, 'a> {
    /// The root of the component it is in, whose ids it sees: the file's,
    /// or an inline one's.
    scope: &'o LjosObject<'a>,
    owner: &'o LjosObject<'a>,
    /// The object `owner` is written in.
    parent: Option<&'o LjosObject<'a>>,
}

struct Reading<'o, 'a> {
    /// The file's inline components, by name.
    components: BTreeMap<&'a str, &'o LjosObject<'a>>,
    by_start: BTreeMap<u32, Handler>,
}

impl<'o, 'a> Reading<'o, 'a> {
    fn component(&mut self, root: &'o LjosObject<'a>) {
        let at = At {
            scope: root,
            owner: root,
            parent: None,
        };
        self.members(at, &[], root);
    }

    /// The handlers among the members of `written`: `at.owner`, or the
    /// group of it `path` leads to.
    fn members(&mut self, at: At<'o, 'a>, path: &[&'a str], written: &'o LjosObject<'a>) {
        for member in &written.members {
            match member {
                LjosMember::Binding(binding) => self.handler(at, path, binding),
                LjosMember::InlineComponent(component) => {
                    self.component(&component.object);
                    continue;
                }
                LjosMember::Object(group) if is_group(group) => {
                    let path = [path, &group.type_name.parts[..]].concat();
                    self.members(at, &path, group);
                    continue;
                }
                _ => {}
            }
            for object in objects_of(member) {
                let inside = At {
                    owner: object,
                    parent: Some(at.owner),
                    ..at
                };
                self.members(inside, &[], object);
            }
        }
    }

    fn handler(&mut self, at: At<'o, 'a>, group: &[&'a str], binding: &'o LjosBinding<'a>) {
        let script = match &binding.value {
            // A handler that is a function declares its own.
            LjosBindingValue::Expression(
                Expression::FunctionExpression(_) | Expression::ArrowFunctionExpression(_),
            )
            | LjosBindingValue::Object(_)
            | LjosBindingValue::Objects(_) => return,
            LjosBindingValue::Expression(it) => Node::Expression(it),
            LjosBindingValue::Statement(it) => Node::Statement(it),
        };
        let name = binding.name.last();
        let Some(handled) = name
            .strip_prefix("on")
            .filter(|handled| handled.starts_with(|c: char| !c.is_ascii_lowercase()))
        else {
            return;
        };
        let parts = &binding.name.parts;
        let path = [group, &parts[..parts.len() - 1]].concat();
        let given = match self.handled_on(at, &path) {
            Some((object, path)) => {
                let on_itself = path.is_empty() && std::ptr::eq(object, at.owner);
                self.signal(object, path, handled, on_itself)
            }
            None => Given::Unseen,
        };
        self.by_start.insert(
            script.start(),
            Handler {
                name: name.to_owned(),
                given,
            },
        );
    }

    /// The object a handler written at `at`, under `path`, is on, with what
    /// of the path leads on from it.
    fn handled_on<'p>(
        &self,
        at: At<'o, 'a>,
        path: &'p [&'a str],
    ) -> Option<(&'o LjosObject<'a>, &'p [&'a str])> {
        match at.owner.type_name.last() {
            // With no `target`, it is of the object it is written in.
            "Connections" if !names(at.owner, "target") => Some((at.parent?, path)),
            "Connections" => Some((self.target(at)?, path)),
            // `PropertyChanges { button.onClicked: … }`, or with a target.
            "PropertyChanges" => match path.split_first() {
                Some((id, rest)) if !names(at.owner, "target") => {
                    Some((self.with_id(at.scope, id)?, rest))
                }
                _ => Some((self.target(at)?, path)),
            },
            _ => Some((at.owner, path)),
        }
    }

    /// The names of the signal `on<handled>` handles on what `path` leads
    /// to from `object`: a signal of its own, or of one of the inline
    /// components it is made of.
    fn signal(
        &self,
        mut object: &'o LjosObject<'a>,
        path: &[&'a str],
        handled: &str,
        on_itself: bool,
    ) -> Given {
        let elsewhere = |type_name: String, attached: bool, path: &[&'a str]| {
            Given::Elsewhere(Elsewhere {
                type_name,
                attached,
                path: path.iter().map(|part| (*part).to_owned()).collect(),
                signal: signal_of(handled),
                on_itself,
            })
        };
        let is_type = |part: &str| part.starts_with(|c: char| c.is_ascii_uppercase());
        match path {
            // `T.Overlay.onPressed`.
            [qualifier, name, rest @ ..] if is_type(qualifier) && is_type(name) => {
                return elsewhere(format!("{qualifier}.{name}"), true, rest);
            }
            [name, rest @ ..] if is_type(name) => {
                return elsewhere((*name).to_owned(), true, rest);
            }
            _ => {}
        }
        // No more of them than there are, also where they go in a circle.
        for _ in 0..=self.components.len() {
            if let Some(name) = path.first() {
                if property(object, |declared| declared == *name).is_some() {
                    // What it holds has a type, which may be any built on
                    // the one the file says.
                    return Given::Unseen;
                }
            } else if let Some(signal) = signal_handled(object, handled) {
                return Given::Names(parameters(signal));
            } else if let Some(changed) = handled.strip_suffix("Changed")
                && property(object, |declared| handles(changed, declared)).is_some()
            {
                return Given::Names(Vec::new());
            }
            let base = object.type_name.as_simple();
            match base.and_then(|name| self.components.get(name)) {
                Some(component) => object = component,
                None => return elsewhere(object.type_name.to_string(), false, path),
            }
        }
        Given::Unseen
    }

    /// The object the `target` of `at.owner` names by its id.
    fn target(&self, at: At<'o, 'a>) -> Option<&'o LjosObject<'a>> {
        self.with_id(at.scope, named_by(at.owner, "target")?)
    }

    /// The object with the id `id` in the component `scope` is the root of.
    /// None where two have it, each in a `Component` of its own: which one
    /// is meant is not seen here.
    fn with_id(&self, scope: &'o LjosObject<'a>, id: &str) -> Option<&'o LjosObject<'a>> {
        fn find<'o, 'a>(object: &'o LjosObject<'a>, id: &str, found: &mut Vec<&'o LjosObject<'a>>) {
            if named_by(object, "id") == Some(id) {
                found.push(object);
            }
            for member in &object.members {
                // An inline component's ids are its own.
                if !matches!(member, LjosMember::InlineComponent(_)) {
                    for object in objects_of(member) {
                        find(object, id, found);
                    }
                }
            }
        }
        let mut found = Vec::new();
        find(scope, id, &mut found);
        match found[..] {
            [object] => Some(object),
            _ => None,
        }
    }
}

/// The names of `signal`'s parameters.
pub(crate) fn parameters(signal: &LjosSignalDeclaration<'_>) -> Vec<String> {
    let names = signal.params.iter().map(|p| p.name.name.to_string());
    names.collect()
}

/// The signal of `object`'s own that `on<handled>` handles.
fn signal_handled<'o, 'a>(
    object: &'o LjosObject<'a>,
    handled: &str,
) -> Option<&'o LjosSignalDeclaration<'a>> {
    object.members.iter().find_map(|member| match member {
        LjosMember::Signal(signal) if handles(handled, &signal.name.name) => Some(signal),
        _ => None,
    })
}

/// The property `object` declares whose name `is`.
fn property<'o, 'a>(
    object: &'o LjosObject<'a>,
    is: impl Fn(&str) -> bool,
) -> Option<&'o LjosPropertyDeclaration<'a>> {
    object.members.iter().find_map(|member| match member {
        LjosMember::Property(property) if is(&property.name.name) => Some(property),
        _ => None,
    })
}

/// Whether `object` sets its `property`.
fn names(object: &LjosObject<'_>, property: &str) -> bool {
    object.members.iter().any(|member| {
        matches!(member, LjosMember::Binding(binding) if binding.name.as_simple() == Some(property))
    })
}

/// The name `object`'s `property` is: `button` of `target: button`.
fn named_by<'a>(object: &LjosObject<'a>, property: &str) -> Option<&'a str> {
    object.members.iter().find_map(|member| match member {
        LjosMember::Binding(binding) if binding.name.as_simple() == Some(property) => {
            match &binding.value {
                LjosBindingValue::Expression(Expression::Identifier(name)) => {
                    Some(name.name.as_str())
                }
                _ => None,
            }
        }
        _ => None,
    })
}

/// Whether `on<handled>` handles the signal `name`.
fn handles(handled: &str, name: &str) -> bool {
    signal_of(handled) == signal_of(name)
}

/// The signal `on<handled>` handles: `picked` of `Picked`, `_picked` of
/// `_Picked`.
pub(crate) fn signal_of(handled: &str) -> String {
    let letters = handled.trim_start_matches('_');
    let mut chars = letters.chars();
    let first = chars.next().map(|first| first.to_ascii_lowercase());
    let underscores = &handled[..handled.len() - letters.len()];
    underscores.chars().chain(first).chain(chars).collect()
}
