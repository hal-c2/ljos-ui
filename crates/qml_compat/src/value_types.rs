//! Where a file's scripts name a value type of Qt's, which Ljós's API has
//! no names for.
//!
//! Under `pragma ValueTypeBehavior: Addressable` a script reads `rect` as
//! the type (`v as rect`, `v instanceof rect`), and in a lowered file as
//! what makes a rect. A file whose scripts read no such name says the same
//! once lowered, whatever its pragmas say.

use std::collections::BTreeMap;

use ljos_syntax::ast::{
    LjosBinding, LjosBindingValue, LjosDocument, LjosImportSource, LjosMember, LjosObject,
    LjosSignalDeclaration,
};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, AssignmentTargetPropertyIdentifier, Expression,
    IdentifierReference, TSAsExpression, TSType, TSTypeName,
};
use oxc_ast_visit::{Visit, walk};

use crate::{
    Kept,
    bindings::{Bindings, Node},
    cause::Cause,
};

/// The first value type the file's scripts name on its own, where its pragma
/// lets them. One named through an import (`Q.rect`) is told of with the
/// import's name ([`crate::unalias`]).
pub(crate) fn named(document: &LjosDocument<'_>) -> Option<Kept> {
    let on = ljos_syntax::pragma_sets(
        document,
        "ValueTypeBehavior",
        "Addressable",
        "Inaddressable",
    );
    if !on {
        return None;
    }
    let objects = Objects::of(&document.root);
    let mut reads = Reads {
        modules: document
            .imports
            .iter()
            .filter(|import| import.alias.is_none())
            .filter_map(|import| match &import.source {
                LjosImportSource::Module(uri) => Some(uri.to_string()),
                LjosImportSource::Path(_) => None,
            })
            .collect(),
        own: Bindings::default(),
        given: Vec::new(),
        found: None,
    };
    each_member(&document.root, &mut |at, member| match member {
        // An id names, and reads nothing.
        LjosMember::Binding(binding) if binding.name.as_simple() == Some("id") => {}
        LjosMember::Binding(binding) => reads.value(&binding.value, objects.given(at, binding)),
        LjosMember::Property(property) => {
            if let Some(value) = &property.value {
                reads.value(value, Vec::new());
            }
        }
        LjosMember::Function(function) => reads.script(Node::Function(function), Vec::new()),
        LjosMember::Object(_)
        | LjosMember::InlineComponent(_)
        | LjosMember::Signal(_)
        | LjosMember::Enum(_) => {}
    });
    let (name, at) = reads.found?;
    Some(Kept {
        cause: Cause::ValueTypeNamed { name },
        at: at as usize,
    })
}

/// Where a member stands.
#[derive(Clone, Copy)]
struct At<'o, 'a> {
    /// The root of the component it is in, whose ids it sees: the file's,
    /// or an inline one's.
    scope: &'o LjosObject<'a>,
    owner: &'o LjosObject<'a>,
}

/// Every member of `root` and of the objects in it, in order.
fn each_member<'o, 'a>(
    root: &'o LjosObject<'a>,
    f: &mut dyn FnMut(At<'o, 'a>, &'o LjosMember<'a>),
) {
    let at = At {
        scope: root,
        owner: root,
    };
    each_member_in(at, f);
}

fn each_member_in<'o, 'a>(at: At<'o, 'a>, f: &mut dyn FnMut(At<'o, 'a>, &'o LjosMember<'a>)) {
    let inside = |owner| At { owner, ..at };
    for member in &at.owner.members {
        f(at, member);
        let held = match member {
            LjosMember::Binding(binding) => Some(&binding.value),
            LjosMember::Property(property) => property.value.as_ref(),
            LjosMember::Object(child) => {
                each_member_in(inside(child), f);
                None
            }
            LjosMember::InlineComponent(component) => {
                each_member(&component.object, f);
                None
            }
            LjosMember::Signal(_) | LjosMember::Function(_) | LjosMember::Enum(_) => None,
        };
        match held {
            Some(LjosBindingValue::Object(object)) => each_member_in(inside(object), f),
            Some(LjosBindingValue::Objects(objects)) => {
                for object in objects {
                    each_member_in(inside(object), f);
                }
            }
            Some(LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_)) | None => {}
        }
    }
}

/// The objects of a file, by which a handler finds its signal.
struct Objects<'o, 'a> {
    root: &'o LjosObject<'a>,
    /// The file's inline components, by name.
    components: BTreeMap<&'a str, &'o LjosObject<'a>>,
}

impl<'o, 'a> Objects<'o, 'a> {
    fn of(root: &'o LjosObject<'a>) -> Self {
        let mut components = BTreeMap::new();
        each_member(root, &mut |_, member| {
            if let LjosMember::InlineComponent(component) = member {
                components.insert(component.name.name.as_str(), &component.object);
            }
        });
        Self { root, components }
    }

    /// The names `binding`'s script, a handler of `owner`'s, has from the
    /// signal it handles: `color` in `onPicked: shown = color` where `owner`
    /// has a `signal picked(string color)`. A handler that is a function
    /// declares its own.
    fn given(&self, at: At<'o, 'a>, binding: &LjosBinding<'a>) -> Vec<&'a str> {
        if let LjosBindingValue::Expression(
            Expression::FunctionExpression(_) | Expression::ArrowFunctionExpression(_),
        ) = &binding.value
        {
            return Vec::new();
        }
        let handled = binding
            .name
            .as_simple()
            .and_then(|name| name.strip_prefix("on"));
        let object = match at.owner.type_name.last() {
            "Connections" => self.target(at),
            _ => Some(at.owner),
        };
        let signal = handled
            .zip(object)
            .and_then(|(handled, object)| self.signal(object, handled));
        signal.map_or_else(Vec::new, |signal| {
            let params = signal.params.iter();
            params.map(|param| param.name.name.as_str()).collect()
        })
    }

    /// The signal `on<handled>` handles on `object`: its own, or one of the
    /// inline components it is made of. What another file declares is not
    /// seen here, and its handler's names count as read.
    fn signal(
        &self,
        mut object: &'o LjosObject<'a>,
        handled: &str,
    ) -> Option<&'o LjosSignalDeclaration<'a>> {
        // No more of them than there are, also where they go in a circle.
        for _ in 0..=self.components.len() {
            let own = object.members.iter().find_map(|member| match member {
                LjosMember::Signal(signal) if handles(handled, &signal.name.name) => Some(signal),
                _ => None,
            });
            if own.is_some() {
                return own;
            }
            object = self.components.get(object.type_name.as_simple()?)?;
        }
        None
    }

    /// The object a `Connections` names as its `target` by its id. None
    /// where two have that id, each in a `Component` of its own: which one
    /// is meant is not seen here.
    fn target(&self, at: At<'o, 'a>) -> Option<&'o LjosObject<'a>> {
        let id = named_by(at.owner, "target")?;
        let mut found: Vec<&'o LjosObject<'a>> = Vec::new();
        each_member(self.root, &mut |other, member| {
            if std::ptr::eq(other.scope, at.scope) && name_given(member, "id") == Some(id) {
                found.push(other.owner);
            }
        });
        match found[..] {
            [target] => Some(target),
            _ => None,
        }
    }
}

/// The name `object`'s `property` is: `button` of `target: button`.
fn named_by<'a>(object: &LjosObject<'a>, property: &str) -> Option<&'a str> {
    object
        .members
        .iter()
        .find_map(|member| name_given(member, property))
}

/// The name `member` gives `property`, where it gives it one.
fn name_given<'a>(member: &LjosMember<'a>, property: &str) -> Option<&'a str> {
    match member {
        LjosMember::Binding(binding) if binding.name.as_simple() == Some(property) => {
            match &binding.value {
                LjosBindingValue::Expression(Expression::Identifier(name)) => {
                    Some(name.name.as_str())
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether `on<handled>` handles the signal `name`.
fn handles(handled: &str, name: &str) -> bool {
    let mut name = name.chars();
    name.next().is_some_and(|first| {
        handled
            .strip_prefix(first.to_ascii_uppercase())
            .is_some_and(|rest| rest == name.as_str())
    })
}

struct Reads<'a> {
    /// What the file imports under no name.
    modules: Vec<String>,
    /// What the script being read binds.
    own: Bindings,
    /// What it has from the signal it handles.
    given: Vec<&'a str>,
    /// The first name read that is a value type, and where.
    found: Option<(String, u32)>,
}

impl<'a> Reads<'a> {
    fn value(&mut self, value: &LjosBindingValue<'a>, given: Vec<&'a str>) {
        match value {
            LjosBindingValue::Expression(it) => self.script(Node::Expression(it), given),
            LjosBindingValue::Statement(it) => self.script(Node::Statement(it), given),
            LjosBindingValue::Object(_) | LjosBindingValue::Objects(_) => {}
        }
    }

    fn script(&mut self, node: Node<'_, 'a>, given: Vec<&'a str>) {
        self.own = Bindings::of(node);
        self.given = given;
        node.visit(self);
    }

    /// The compiler's rule: a name of a type the file imports is the type
    /// wherever it is read, over an id or a property of the name, unless the
    /// script binds it.
    fn read(&mut self, name: &str, at: u32) {
        if self.found.is_none()
            && !self.own.binds(name, at)
            && !self.given.contains(&name)
            && self
                .modules
                .iter()
                .any(|module| qt_types::has_value_type(module, name))
        {
            self.found = Some((name.to_owned(), at));
        }
    }
}

impl<'a> Visit<'a> for Reads<'a> {
    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        self.read(&it.name, it.span.start);
    }

    // The type of a cast is a name the script reads, and any other type
    // (`a: rect`) is one it does not.
    fn visit_ts_as_expression(&mut self, it: &TSAsExpression<'a>) {
        self.visit_expression(&it.expression);
        let mut ty = &it.type_annotation;
        while let TSType::TSParenthesizedType(inner) = ty {
            ty = &inner.type_annotation;
        }
        match ty {
            // TypeScript has a type of the name.
            TSType::TSStringKeyword(it) => self.read("string", it.span.start),
            TSType::TSTypeReference(named) if named.type_arguments.is_none() => {
                if let TSTypeName::IdentifierReference(name) = &named.type_name {
                    self.read(&name.name, name.span.start);
                }
            }
            _ => {}
        }
    }

    fn visit_ts_type(&mut self, _: &TSType<'a>) {}

    // A name that is written is the property: `size = 3` reads no type, and
    // `size += 1` does.
    fn visit_assignment_expression(&mut self, it: &AssignmentExpression<'a>) {
        if !it.operator.is_assign()
            && let AssignmentTarget::AssignmentTargetIdentifier(name) = &it.left
        {
            self.visit_identifier_reference(name);
        }
        walk::walk_assignment_expression(self, it);
    }

    fn visit_assignment_target(&mut self, it: &AssignmentTarget<'a>) {
        if !matches!(it, AssignmentTarget::AssignmentTargetIdentifier(_)) {
            walk::walk_assignment_target(self, it);
        }
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        it: &AssignmentTargetPropertyIdentifier<'a>,
    ) {
        if let Some(init) = &it.init {
            self.visit_expression(init);
        }
    }
}
