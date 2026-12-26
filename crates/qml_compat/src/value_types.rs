//! Where a file's scripts name a value type of Qt's, which Ljós's API has
//! no names for.
//!
//! Under `pragma ValueTypeBehavior: Addressable` a script reads `rect` as
//! the type (`v as rect`, `v instanceof rect`), and in a lowered file as
//! what makes a rect. A file whose scripts read no such name says the same
//! once lowered, whatever its pragmas say.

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
    let mut signals = Vec::new();
    each_member(&document.root, &mut |member| {
        if let LjosMember::Signal(signal) = member {
            signals.push(signal);
        }
    });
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
    each_member(&document.root, &mut |member| match member {
        // An id names, and reads nothing.
        LjosMember::Binding(binding) if binding.name.as_simple() == Some("id") => {}
        LjosMember::Binding(binding) => reads.value(&binding.value, given(binding, &signals)),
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

/// Every member of `object` and of the objects in it, in order.
fn each_member<'o, 'a>(object: &'o LjosObject<'a>, f: &mut dyn FnMut(&'o LjosMember<'a>)) {
    for member in &object.members {
        f(member);
        let held = match member {
            LjosMember::Binding(binding) => Some(&binding.value),
            LjosMember::Property(property) => property.value.as_ref(),
            LjosMember::Object(child) => {
                each_member(child, f);
                None
            }
            LjosMember::InlineComponent(component) => {
                each_member(&component.object, f);
                None
            }
            LjosMember::Signal(_) | LjosMember::Function(_) | LjosMember::Enum(_) => None,
        };
        match held {
            Some(LjosBindingValue::Object(object)) => each_member(object, f),
            Some(LjosBindingValue::Objects(objects)) => {
                for object in objects {
                    each_member(object, f);
                }
            }
            Some(LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_)) | None => {}
        }
    }
}

/// The names `binding`'s script has from the signal it handles, one of the
/// file's `signals`: `color` in `onPicked: shown = color` of a
/// `signal picked(string color)`. A handler that is a function declares its
/// own.
fn given<'a>(binding: &LjosBinding<'a>, signals: &[&LjosSignalDeclaration<'a>]) -> Vec<&'a str> {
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
    let Some(handled) = handled else {
        return Vec::new();
    };
    signals
        .iter()
        .filter(|signal| {
            let mut name = signal.name.name.chars();
            name.next().is_some_and(|first| {
                handled
                    .strip_prefix(first.to_ascii_uppercase())
                    .is_some_and(|rest| rest == name.as_str())
            })
        })
        .flat_map(|signal| signal.params.iter().map(|param| param.name.name.as_str()))
        .collect()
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
