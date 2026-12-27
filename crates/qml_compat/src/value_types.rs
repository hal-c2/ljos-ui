//! Where a file's scripts name a value type of Qt's, which Ljós's API has
//! no names for.
//!
//! Under `pragma ValueTypeBehavior: Addressable` a script reads `rect` as
//! the type (`v as rect`, `v instanceof rect`), and in a lowered file as
//! what makes a rect. A file whose scripts read no such name says the same
//! once lowered, whatever its pragmas say.

use ljos_syntax::ast::{LjosBindingValue, LjosDocument, LjosImportSource, LjosMember, LjosObject};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, AssignmentTargetPropertyIdentifier,
    IdentifierReference, TSAsExpression, TSType, TSTypeName,
};
use oxc_ast_visit::{Visit, walk};

use crate::{
    Kept,
    bindings::{Bindings, Node},
    cause::Cause,
    handlers::Handlers,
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
        handlers: Handlers::of(document),
        own: Bindings::default(),
        found: None,
    };
    reads.object(&document.root);
    let (name, at) = reads.found?;
    Some(Kept {
        cause: Cause::ValueTypeNamed { name },
        at: at as usize,
    })
}

struct Reads {
    /// What the file imports under no name.
    modules: Vec<String>,
    handlers: Handlers,
    /// What the script being read binds.
    own: Bindings,
    /// The first name read that is a value type, and where.
    found: Option<(String, u32)>,
}

impl Reads {
    fn object(&mut self, object: &LjosObject<'_>) {
        for member in &object.members {
            match member {
                // An id names, and reads nothing.
                LjosMember::Binding(binding) if binding.name.as_simple() == Some("id") => {}
                LjosMember::Binding(binding) => self.value(&binding.value),
                LjosMember::Property(property) => {
                    if let Some(value) = &property.value {
                        self.value(value);
                    }
                }
                LjosMember::Function(function) => self.script(Node::Function(function)),
                LjosMember::Object(child) => self.object(child),
                LjosMember::InlineComponent(component) => self.object(&component.object),
                LjosMember::Signal(_) | LjosMember::Enum(_) => {}
            }
        }
    }

    fn value(&mut self, value: &LjosBindingValue<'_>) {
        match value {
            LjosBindingValue::Expression(it) => self.script(Node::Expression(it)),
            LjosBindingValue::Statement(it) => self.script(Node::Statement(it)),
            LjosBindingValue::Object(object) => self.object(object),
            LjosBindingValue::Objects(objects) => objects.iter().for_each(|o| self.object(o)),
        }
    }

    fn script(&mut self, node: Node<'_, '_>) {
        self.own = Bindings::of(node, self.handlers.declared_here(node));
        node.visit(self);
    }

    /// The compiler's rule: a name of a type the file imports is the type
    /// wherever it is read, over an id or a property of the name, unless the
    /// script binds it.
    fn read(&mut self, name: &str, at: u32) {
        if self.found.is_none()
            && !self.own.binds(name, at)
            && self
                .modules
                .iter()
                .any(|module| qt_types::has_value_type(module, name))
        {
            self.found = Some((name.to_owned(), at));
        }
    }
}

impl<'a> Visit<'a> for Reads {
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
